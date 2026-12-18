//! What the checks look at in one toolpath: heights, rates, depths, tabs and edges.

use super::Finding;
use super::Level;
use crate::{Job, Toolpath, Units};
use burin_base::i18n::tr;
use burin_cam::toolpath::{self, OpKind};
use burin_model3d::relief::ToolKind;

/// The thinnest tab that holds a part reliably, in millimetres. A rule of thumb.
const THINNEST_TAB_MM: f64 = 1.0;

/// Cutting a little into the board under the material is how a part comes free: only more is said.
const THROUGH_MARGIN_MM: f64 = 1.0;

/// Passes deeper than this many times the tool's diameter.
const DEEPEST_PASS_IN_DIAMETERS: f64 = 2.0;

/// What is being said about one toolpath.
struct Said {
    /// The toolpath's name.
    toolpath: String,
    out: Vec<Finding>,
}

impl Said {
    fn say(&mut self, level: Level, text: String) {
        self.out.push(Finding { level, toolpath: self.toolpath.clone(), text });
    }
}

/// Everything worth saying about one toolpath. `top` is the material's top, where Z is 0.
pub fn check_toolpath(tp: &Toolpath, job: &Job, machine: &toolpath::Machine) -> Vec<Finding> {
    let mut said = Said { toolpath: tp.op.name.clone(), out: Vec::new() };
    let moves = toolpath::working_moves(tp.moves());

    check_rates(&tp.op.tool, &mut said);
    check_shapes(tp, job, &mut said);
    check_depths(tp, job, moves, &mut said);

    check_moves(tp, job, moves, &mut said);
    // The core's own rule: with any of these it makes no toolpath, so moves kept from before are all there is.
    for fault in machine.height_faults() {
        said.say(Level::Danger, fault.text().into());
    }
    said.out
}

/// How far apart two points still count as the same spot, in the job's units: a thousandth of a millimetre.
fn same_spot(metric: bool) -> f64 {
    if metric {
        0.001
    } else {
        0.001 / 25.4
    }
}

/// Rates the machine could not run at.
fn check_rates(tool: &toolpath::Tool, said: &mut Said) {
    if tool.feed <= 0.0 || tool.plunge <= 0.0 {
        said.say(Level::Danger, tr("The feed or plunge rate is 0: the machine may refuse the file, or cut at its own speed.").into());
    }
    if tool.rpm <= 0.0 && !matches!(tool.kind, ToolKind::Drill) {
        said.say(Level::Danger, tr("The spindle speed is 0.").into());
    }
}

/// Shapes outside the material, left out of the cut. With all of them out it was not calculated
/// again: its moves are from before, when they fitted.
fn check_shapes(tp: &Toolpath, job: &Job, said: &mut Said) {
    let size = toolpath::JobSize::new(job.width(), job.height(), job.thickness());
    let Some(note) = toolpath::left_out_note(&tp.op, &size) else { return };
    said.say(if toolpath::none_in_material(&tp.op, &size) { Level::Danger } else { Level::Check }, note);
}

/// How deep it goes: past the tool's cutting length, past the board, a carving held back, passes
/// and tabs.
fn check_depths(tp: &Toolpath, job: &Job, moves: &[toolpath::Move], said: &mut Said) {
    let tool = &tp.op.tool;
    let metric = tool.metric;
    let unit = if metric { Units::Mm } else { Units::Inches }.word();
    let tol = same_spot(metric) * 10.0;
    let deepest = toolpath::deepest_move(moves);
    if tool.flute_length > 0.0 && deepest > tool.flute_length + tol {
        said.say(
            Level::Danger,
            tf!(
                "It cuts {} {unit} deep, but the tool only cuts {} {unit}: the shank or the holder would rub.",
                toolpath::trim(deepest),
                toolpath::trim(tool.flute_length)
            ),
        );
    }
    let margin = if metric { THROUGH_MARGIN_MM } else { THROUGH_MARGIN_MM / 25.4 };
    if deepest > job.deepest_allowed() + margin {
        said.say(
            Level::Check,
            tf!("It goes {} {unit} past the bottom of what's under it.", toolpath::trim(deepest - job.deepest_allowed())),
        );
    }
    // A carving held back by its bit or by the material: its wide parts are cut flat there.
    if let Some(depth) = toolpath::carve_held(&tp.op, moves, job.thickness()) {
        said.say(
            Level::Check,
            tf!("The carving was limited to {} {unit} deep because the material is not thick enough: its wide parts are cut flat at that depth.", toolpath::trim(depth)),
        );
    }
    // A carving deeper than the cone of its bit: sound in passes, worth knowing.
    if let Some((depth, cone)) = toolpath::carve_below_point(&tp.op, moves) {
        said.say(
            Level::Check,
            tf!("The carving goes {} {unit} deep, deeper than the point of the bit is tall ({} {unit}): below that the straight part of the bit cuts.", toolpath::trim(depth), toolpath::trim(cone)),
        );
    }
    if matches!(tool.kind, ToolKind::EndMill | ToolKind::BallNose)
        && tool.dia > 0.0
        && tool.pass_depth > tool.dia * DEEPEST_PASS_IN_DIAMETERS + tol
    {
        said.say(
            Level::Check,
            tf!("Each pass goes {} {unit} deep, more than twice the tool's diameter: a lot to ask of it.", toolpath::trim(tool.pass_depth)),
        );
    }
    if tp.op.kind == OpKind::Profile && tp.op.tabs {
        let thinnest = if metric { THINNEST_TAB_MM } else { THINNEST_TAB_MM / 25.4 };
        if tp.op.tab_thickness < thinnest - tol {
            said.say(
                Level::Check,
                tf!("Its tabs are {} {unit} thick: thin enough to break before the cut ends.", toolpath::trim(tp.op.tab_thickness)),
            );
        }
    }
}

/// Its moves one by one: fast ones below the top of the material, cuts outside it.
fn check_moves(tp: &Toolpath, job: &Job, moves: &[toolpath::Move], said: &mut Said) {
    let tool = &tp.op.tool;
    let metric = tool.metric;
    let unit = if metric { Units::Mm } else { Units::Inches }.word();
    let tol = same_spot(metric) * 10.0;
    // Fast moves across the material, below its top.
    let mut low_rapids = 0;
    let mut lowest: f64 = 0.0;
    // Cutting outside the material, past the tool's own width.
    let reach = tool.dia / 2.0 + tol;
    let mut outside = 0;
    let mut last: Option<[f64; 3]> = None;
    for m in moves {
        if let Some(p) = last {
            let across = (m.p[0] - p[0]).hypot(m.p[1] - p[1]) > same_spot(metric);
            if m.rapid && across && m.p[2].min(p[2]) < -tol {
                low_rapids += 1;
                lowest = lowest.min(m.p[2].min(p[2]));
            }
        }
        if !m.rapid && (m.p[0] < -reach || m.p[1] < -reach || m.p[0] > job.width() + reach || m.p[1] > job.height() + reach) {
            outside += 1;
        }
        last = Some(m.p);
    }
    if low_rapids > 0 {
        said.say(Level::Danger, tn!(low_rapids, "{} fast move goes across below the top of the material, down to {} {unit}: unless that part is already cut away, the tool would hit it.", "{} fast moves go across below the top of the material, down to {} {unit}: unless that part is already cut away, the tool would hit it.", low_rapids, toolpath::trim(-lowest)));
    }
    if outside > 0 {
        said.say(
            Level::Check,
            tn!(outside, "{} cutting move is outside the material.", "{} cutting moves are outside the material.", outside),
        );
    }
}
