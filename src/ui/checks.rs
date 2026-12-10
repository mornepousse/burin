//! Looking over the toolpaths before they're cut: what could break a tool, mark the work or hit the
//! machine. None of it stops a file being saved for good:
//! the person decides, once told.

use crate::app::*;
use crate::dialog;
use crate::i18n::tr;
use crate::relief::ToolKind;
use crate::toolpath::{self, OpKind};
use egui::RichText;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// Likely to break a tool, ruin the work or hit something.
    Danger,
    /// Often meant, but worth a look.
    Check,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub level: Level,
    pub toolpath: String,
    pub text: String,
}

/// The thinnest tab that holds a part reliably, in millimetres. A rule of thumb.
const THINNEST_TAB_MM: f64 = 1.0;
/// Cutting a little into the board under the material is how a part comes free: only more is said.
const THROUGH_MARGIN_MM: f64 = 1.0;
/// Passes deeper than this many times the tool's diameter.
const DEEPEST_PASS_IN_DIAMETERS: f64 = 2.0;

fn same_spot(metric: bool) -> f64 {
    if metric {
        0.001
    } else {
        0.001 / 25.4
    }
}

/// Everything worth saying about one toolpath. `top` is the material's top, where Z is 0.
pub fn check_toolpath(tp: &Toolpath, job: &Job, machine: &toolpath::Machine) -> Vec<Finding> {
    let mut out = Vec::new();
    let name = tp.op.name.clone();
    let mut say = |level: Level, text: String| out.push(Finding { level, toolpath: name.clone(), text });
    let tool = &tp.op.tool;
    let metric = tool.metric;
    let unit = if metric { "mm" } else { "in" };
    let tol = same_spot(metric) * 10.0;
    let moves = toolpath::working_moves(&tp.moves);

    if tool.feed <= 0.0 || tool.plunge <= 0.0 {
        say(Level::Danger, tr("The feed or plunge rate is 0: the machine may refuse the file, or cut at its own speed.").into());
    }
    if tool.rpm <= 0.0 && !matches!(tool.kind, ToolKind::Drill) {
        say(Level::Danger, tr("The spindle speed is 0.").into());
    }
    let deepest = toolpath::deepest_move(moves);
    if tool.flute_length > 0.0 && deepest > tool.flute_length + tol {
        say(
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
        say(Level::Check, tf!("It goes {} {unit} past the bottom of what's under it.", toolpath::trim(deepest - job.deepest_allowed())));
    }
    // A carving held back by its bit or by the material: its wide parts are cut flat there.
    if let Some(depth) = toolpath::carve_held(&tp.op, moves, job.thickness) {
        say(
            Level::Check,
            tf!("The carving was limited to {} {unit} deep because the material is not thick enough: its wide parts are cut flat at that depth.", toolpath::trim(depth)),
        );
    }
    // A carving deeper than the cone of its bit: sound in passes, worth knowing.
    if let Some((depth, cone)) = toolpath::carve_below_point(&tp.op, moves) {
        say(
            Level::Check,
            tf!("The carving goes {} {unit} deep, deeper than the point of the bit is tall ({} {unit}): below that the straight part of the bit cuts.", toolpath::trim(depth), toolpath::trim(cone)),
        );
    }
    if matches!(tool.kind, ToolKind::EndMill | ToolKind::BallNose)
        && tool.dia > 0.0
        && tool.pass_depth > tool.dia * DEEPEST_PASS_IN_DIAMETERS + tol
    {
        say(
            Level::Check,
            tf!("Each pass goes {} {unit} deep, more than twice the tool's diameter: a lot to ask of it.", toolpath::trim(tool.pass_depth)),
        );
    }
    if tp.op.kind == OpKind::Profile && tp.op.tabs {
        let thinnest = if metric { THINNEST_TAB_MM } else { THINNEST_TAB_MM / 25.4 };
        if tp.op.tab_thickness < thinnest - tol {
            say(
                Level::Check,
                tf!("Its tabs are {} {unit} thick: thin enough to break before the cut ends.", toolpath::trim(tp.op.tab_thickness)),
            );
        }
    }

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
        if !m.rapid && (m.p[0] < -reach || m.p[1] < -reach || m.p[0] > job.width + reach || m.p[1] > job.height + reach) {
            outside += 1;
        }
        last = Some(m.p);
    }
    if low_rapids > 0 {
        say(Level::Danger, tf!("{} fast moves go across below the top of the material, down to {} {unit}: unless that part is already cut away, the tool would hit it.", low_rapids, toolpath::trim(-lowest)));
    }
    if outside > 0 {
        say(Level::Check, tf!("{} cutting moves are outside the material.", outside));
    }
    if machine.safe_z <= tol {
        say(Level::Danger, tr("The clearance height is at or below the top of the material.").into());
    }
    if machine.home[2] < machine.safe_z - tol {
        say(Level::Check, tr("The home position is lower than the clearance height: going there could drag across the material.").into());
    }
    out
}

/// How far the machine file may stray from the toolpath it was written from, in millimetres: its
/// arcs follow the curves the toolpath draws as small sides, so a little more than the arc tolerance.
/// Other programs simulate the file itself before it's cut (CAMotics), and
/// LinuxCNC refuses arcs whose ends don't agree.
const FILE_STRAY_MM: f64 = 0.2;

/// Reads the toolpath's machine file back as the machine would, and checks that it goes where the
/// toolpath does and cuts all of it. Says nothing for a file Burin can't read back.
fn file_follows(app: &App, tp: &Toolpath) -> Option<Finding> {
    if app.resume.from.is_some() {
        return None;
    }
    let text = app.gcode_from(&[tp], &tp.op.name)?;
    let read = crate::gcodein::read(&text);
    if !read.moves.iter().any(|m| !m.rapid) {
        return None;
    }
    let (origin, z_shift, k) = app.output_space();
    let expected: Vec<toolpath::Move> = tp
        .moves
        .iter()
        .map(|m| toolpath::Move { p: [(m.p[0] - origin[0]) * k, (m.p[1] - origin[1]) * k, (m.p[2] + z_shift) * k], ..*m })
        .collect();
    let mm = if app.doc.job.units == Units::Mm { 1.0 } else { 1.0 / 25.4 };
    let limit = FILE_STRAY_MM * mm * k;
    let cuts = |moves: &[toolpath::Move]| moves.iter().filter(|m| !m.rapid).map(|m| m.p).collect::<Vec<_>>();
    // Where the file cuts that the toolpath doesn't go, then what the toolpath cuts that the file misses.
    let (wrong, first) = strays(&cuts(&read.moves), &expected, limit);
    let (missed, missed_at) = strays(&cuts(&expected), &read.moves, limit);
    if wrong + missed == 0 {
        return None;
    }
    let at = first.or(missed_at).unwrap_or_default();
    let unit = if k * mm > 0.5 { "mm" } else { "in" };
    Some(Finding {
        level: Level::Danger,
        toolpath: tp.op.name.clone(),
        text: tf!(
            "Read back, its machine file strays more than {} {unit} from the toolpath at {} points, the first near X{} Y{} Z{}: the machine wouldn't cut what the toolpath shows. Don't run it; save it with another machine, or without arcs.",
            toolpath::trim(limit),
            wrong + missed,
            toolpath::trim(at[0]),
            toolpath::trim(at[1]),
            toolpath::trim(at[2])
        ),
    })
}

/// How many of the points are further than `limit` from every move of `path`, and the first of them.
fn strays(points: &[[f64; 3]], path: &[toolpath::Move], limit: f64) -> (usize, Option<[f64; 3]>) {
    use std::collections::HashMap;
    let cell = (limit * 4.0).max(crate::geom::SAME);
    let key = |x: f64, y: f64| ((x / cell).floor() as i64, (y / cell).floor() as i64);
    // Each move, under every cell it passes over.
    let mut grid: HashMap<(i64, i64), Vec<u32>> = HashMap::new();
    for i in 1..path.len() {
        let (a, b) = (path[i - 1].p, path[i].p);
        let steps = (((b[0] - a[0]).hypot(b[1] - a[1]) / (cell / 2.0)).ceil() as usize).max(1);
        let mut last = None;
        for s in 0..=steps {
            let t = s as f64 / steps as f64;
            let c = key(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t);
            if last != Some(c) {
                let list = grid.entry(c).or_default();
                if list.last() != Some(&(i as u32)) {
                    list.push(i as u32);
                }
                last = Some(c);
            }
        }
    }
    let near = |p: [f64; 3], i: usize| {
        let (a, b) = (path[i - 1].p, path[i].p);
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let len2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
        let t =
            if len2 < 1e-24 { 0.0 } else { (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1] + (p[2] - a[2]) * d[2]) / len2).clamp(0.0, 1.0) };
        let q = [a[0] + d[0] * t - p[0], a[1] + d[1] * t - p[1], a[2] + d[2] * t - p[2]];
        q[0] * q[0] + q[1] * q[1] + q[2] * q[2] <= limit * limit
    };
    let mut count = 0;
    let mut first = None;
    for p in points {
        let (cx, cy) = key(p[0], p[1]);
        let fine =
            (-1..=1).any(|dx| (-1..=1).any(|dy| grid.get(&(cx + dx, cy + dy)).is_some_and(|l| l.iter().any(|i| near(*p, *i as usize)))));
        if !fine {
            count += 1;
            first.get_or_insert(*p);
        }
    }
    (count, first)
}

/// The visible toolpaths, or the one chosen, the most serious first.
pub fn check_all(app: &App, only: Option<usize>) -> Vec<Finding> {
    let machine = app.doc.machine_on_job();
    let mut out: Vec<Finding> = app
        .doc
        .toolpaths
        .iter()
        .enumerate()
        // The same toolpaths as the file: the visible ones of the side shown, or one.
        .filter(|(i, t)| only.map_or(t.visible && app.doc.toolpath_on_side(t), |o| o == *i) && !t.moves.is_empty())
        .flat_map(|(_, t)| {
            let mut found = check_toolpath(t, &app.doc.job, &machine);
            found.extend(file_follows(app, t));
            found
        })
        .collect();
    // Cutting inside a no-go zone: a clamp or a fixture is there.
    if !app.doc.no_go.is_empty() {
        for t in app
            .doc
            .toolpaths
            .iter()
            .enumerate()
            .filter(|(i, t)| only.map_or(t.visible && app.doc.toolpath_on_side(t), |o| o == *i))
            .map(|(_, t)| t)
        {
            if crate::nogo::cuts_inside(&t.moves, &app.doc.no_go) > 0 {
                out.push(Finding {
                    level: Level::Danger,
                    toolpath: t.op.name.clone(),
                    text: crate::i18n::tr("It cuts inside a no-go zone, where a clamp or a fixture is.").into(),
                });
            }
        }
    }
    // What the machine in use can't do: material past its travel, feeds and speeds past its own.
    if let Some(m) = app.machine_in_use() {
        out.extend(app.machine_problems(only).into_iter().map(|text| Finding { level: Level::Check, toolpath: m.name.clone(), text }));
    }
    out.sort_by_key(|f| f.level);
    out
}

/// The look over the toolpaths before cutting.
#[derive(Default)]
pub struct ChecksState {
    /// The look over the toolpaths before cutting: open, asked for by Save (with which toolpath),
    /// and passed for this one save.
    pub open: bool,
    pub for_save: Option<Option<usize>>,
    pub accepted: bool,
}

/// Writing the machine file from a toolpath's cut on, after a stop.
pub struct ResumeState {
    /// Writing the machine file from a toolpath's cut on, after a stop: toolpath, cut from 0.
    pub from: Option<(usize, usize)>,
    pub open: bool,
    pub choice: (usize, usize),
}

impl Default for ResumeState {
    fn default() -> Self {
        ResumeState { from: None, open: false, choice: (0, 1) }
    }
}

impl App {
    /// After a stop: a file from one cut of a toolpath on, then the toolpaths after it.
    pub(crate) fn resume_window(&mut self, ctx: &egui::Context) {
        if !self.resume.open {
            return;
        }
        let mut open = true;
        let mut save = false;
        let (mut index, mut cut) = self.resume.choice;
        let visible: Vec<usize> =
            (0..self.doc.toolpaths.len()).filter(|i| self.doc.toolpaths[*i].visible && !self.doc.toolpaths[*i].moves.is_empty()).collect();
        if !visible.contains(&index) {
            index = visible.first().copied().unwrap_or(0);
        }
        dialog::tool_window(ctx, tr("Start Again From a Cut"), "resume", &mut open).default_width(420.0).show(ctx, |ui| {
            ui.label(
                RichText::new(tr(
                    "After a stop, write a file that starts from one of a toolpath's cuts, then goes on with the toolpaths after it.",
                ))
                .color(crate::theme::MUTED()),
            );
            let Some(tp) = self.doc.toolpaths.get(index) else {
                ui.label(tr("No Toolpaths"));
                return;
            };
            egui::ComboBox::from_id_salt("resume-toolpath").selected_text(tp.op.name.clone()).width(260.0).show_ui(ui, |ui| {
                for i in &visible {
                    ui.selectable_value(&mut index, *i, self.doc.toolpaths[*i].op.name.clone());
                }
            });
            let cuts = toolpath::cuts_of(&self.doc.toolpaths[index].moves, 0);
            cut = cut.clamp(1, cuts.len().max(1));
            ui.horizontal(|ui| {
                ui.label(tr("Cut"));
                ui.add(egui::DragValue::new(&mut cut).range(1..=cuts.len().max(1)));
                ui.label(tf!("of {}", cuts.len()));
            });
            if let Some(c) = cuts.get(cut - 1) {
                let deepest = c.moves.iter().map(|m| m.p[2]).fold(f64::MAX, f64::min);
                ui.label(tf!(
                    "It starts at X {} Y {}, down to {}.",
                    toolpath::trim(c.moves[0].p[0]),
                    toolpath::trim(c.moves[0].p[1]),
                    toolpath::trim(-deepest)
                ));
            }
            ui.add_space(6.0);
            if ui.button(tr("Save From Here...")).clicked() {
                save = true;
            }
        });
        self.resume.choice = (index, cut);
        if save {
            self.resume.from = Some((index, cut - 1));
            self.save_gcode_dialog();
            if !self.checks.open {
                self.resume.from = None;
            }
        }
        self.resume.open = open;
    }

    pub(crate) fn checks_window(&mut self, ctx: &egui::Context) {
        if !self.checks.open {
            return;
        }
        let findings = check_all(self, self.checks.for_save.flatten());
        let mut open = true;
        let mut save_anyway = false;
        dialog::tool_window(ctx, tr("Check Before Cutting"), "checks", &mut open).resizable(true).default_width(560.0).show(ctx, |ui| {
            if findings.is_empty() {
                ui.label(tr("Nothing found. This doesn't replace a dry run above the material."));
            }
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                for f in &findings {
                    let (mark, colour) = match f.level {
                        Level::Danger => (tr("Danger"), crate::theme::ERROR),
                        Level::Check => (tr("Check"), crate::theme::WARNING),
                    };
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(mark).strong().color(colour));
                        ui.label(RichText::new(&f.toolpath).strong());
                        ui.label(&f.text);
                    });
                    ui.add_space(2.0);
                }
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new(tr("Burin can't see clamps, the holder's shape or how the material is held: check those yourself."))
                    .size(12.0)
                    .color(crate::theme::MUTED()),
            );
            if self.checks.for_save.is_some() {
                ui.add_space(6.0);
                if ui.button(tr("Save Anyway")).clicked() {
                    save_anyway = true;
                }
            }
        });
        if save_anyway {
            self.checks.open = false;
            self.checks.accepted = true;
            self.checks.for_save = None;
            self.save_gcode_dialog();
            self.checks.accepted = false;
            self.resume.from = None;
            return;
        }
        if !open {
            self.checks.for_save = None;
            self.resume.from = None;
        }
        self.checks.open = open;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toolpath::Move;

    fn toolpath(points: &[([f64; 3], bool)]) -> Toolpath {
        let mut tool = toolpath::default_tools().into_iter().find(|t| t.metric).unwrap();
        tool.dia = 6.0;
        tool.pass_depth = 3.0;
        let op = toolpath::blank_op(OpKind::Profile, "Around".into(), tool, 5.0, Vec::new());
        let mut moves = vec![Move { p: [0.0, 0.0, 20.0], rapid: true, join: false }];
        moves.extend(points.iter().map(|(p, rapid)| Move { p: *p, rapid: *rapid, join: false }));
        moves.push(Move { p: [0.0, 0.0, 20.0], rapid: true, join: false });
        Toolpath {
            group: None,
            op,
            visible: true,
            color: [0, 0, 0],
            moves: std::sync::Arc::new(moves),
            kept_moves: None,
            kept_steps: None,
            face: 0,
            sheet: 0,
        }
    }

    fn job() -> Job {
        Job { width: 100.0, height: 100.0, thickness: 18.0, units: Units::Mm, ..Default::default() }
    }

    fn machine() -> toolpath::Machine {
        toolpath::Machine { safe_z: 5.0, home: [0.0, 0.0, 20.0], plunge_gap: 2.0, gap_above: 0.0, gap_below: None }
    }

    fn texts(tp: &Toolpath) -> Vec<(Level, String)> {
        check_toolpath(tp, &job(), &machine()).into_iter().map(|f| (f.level, f.text)).collect()
    }

    /// A pocket with long straight walls and round corners, and a round hole: the kinds of path
    /// whose arcs once strayed (a wall written as an arc of hundreds of millimetres).
    fn cut(units: Units) -> Toolpath {
        let mut tool = toolpath::default_tools().into_iter().find(|t| t.metric).unwrap();
        tool.dia = 3.125;
        tool.stepover = 0.9;
        tool.pass_depth = 2.0;
        let shapes = vec![
            crate::geom::Path::closed(crate::geom::rect([40.0, 50.0], 30.0, 80.0, 4.0)),
            crate::geom::Path::closed(crate::geom::circle([80.0, 50.0], 6.0)),
        ];
        let op = toolpath::blank_op(OpKind::Pocket, "Pocket".into(), tool, 2.0, shapes);
        let size = toolpath::JobSize { width: 100.0, height: 100.0, thickness: 18.0 };
        let moves = toolpath::generate(&op, machine(), &size, None).unwrap();
        let _ = units;
        Toolpath {
            group: None,
            op,
            visible: true,
            color: [0, 0, 0],
            moves: std::sync::Arc::new(moves),
            kept_moves: None,
            kept_steps: None,
            face: 0,
            sheet: 0,
        }
    }

    #[test]
    fn every_machine_file_reads_back_as_its_toolpath() {
        for units in [Units::Mm, Units::Inches] {
            for (datum, on_bed) in [(Datum::BottomLeft, false), (Datum::Centre, true)] {
                let mut a = App::default();
                a.doc.job = Job { width: 100.0, height: 100.0, thickness: 18.0, units, datum, z_on_bed: on_bed, ..Default::default() };
                let tp = cut(units);
                for post in 0..toolpath::POSTS.len() {
                    for arcs in [false, true] {
                        a.posts.index = post;
                        a.output.arcs = arcs;
                        assert!(
                            file_follows(&a, &tp).is_none(),
                            "{} {units:?} {datum:?} arcs {arcs}: {:?}",
                            toolpath::POSTS[post].0,
                            file_follows(&a, &tp)
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn the_linuxcnc_corner_tolerance_is_written_only_when_asked() {
        let tp = cut(Units::Mm);
        let mut a = App::default();
        a.doc.job = Job { width: 100.0, height: 100.0, thickness: 18.0, units: Units::Mm, ..Default::default() };
        let mm = toolpath::POSTS.iter().position(|p| p.0 == "Generic G-code (mm) (*.nc)").unwrap();
        let inch = toolpath::POSTS.iter().position(|p| p.0 == "Generic G-code (inch) (*.nc)").unwrap();
        let grbl = toolpath::POSTS.iter().position(|p| p.0.starts_with("GRBL (mm)")).unwrap();
        a.posts.index = mm;
        assert!(!a.gcode_from(&[&tp], "x").unwrap().contains("G64"), "off at first");
        a.output.blend = true;
        let text = a.gcode_from(&[&tp], "x").unwrap();
        assert!(text.contains("G21 G90 G17\nG64 P0.0300\n"), "{}", &text[..120]);
        a.posts.index = inch;
        assert!(a.gcode_from(&[&tp], "x").unwrap().contains("G64 P0.0012\n"));
        a.posts.index = grbl;
        assert!(!a.gcode_from(&[&tp], "x").unwrap().contains("G64"), "GRBL doesn't take it");
        // The file still reads back as its toolpath.
        a.posts.index = mm;
        assert!(file_follows(&a, &tp).is_none());
    }

    #[test]
    fn a_file_that_strays_from_its_toolpath_is_caught() {
        let square: Vec<Move> = [[0.0, 0.0], [50.0, 0.0], [50.0, 50.0], [0.0, 50.0], [0.0, 0.0]]
            .iter()
            .map(|q| Move { p: [q[0], q[1], -2.0], rapid: false, join: false })
            .collect();
        // A wall written as a wide arc: right at its ends, a millimetre off in its middle.
        let text = "G21 G90 G91.1\nG0 X0 Y0 Z5\nG1 Z-2 F100\nG1 X50\nG3 X50 Y50 I-312 J25\nG1 X0\nG1 Y0\n";
        let read = crate::gcodein::read(text);
        let points: Vec<[f64; 3]> = read.moves.iter().filter(|m| !m.rapid).map(|m| m.p).collect();
        let (off, first) = strays(&points, &square, 0.2);
        assert!(off > 0, "the bulge is found");
        assert!((first.unwrap()[0] - 50.0).abs() > 0.2, "{first:?}");
        // The same file with the wall straight says nothing.
        let read = crate::gcodein::read(&text.replace("G3 X50 Y50 I-312 J25", "G1 Y50"));
        let points: Vec<[f64; 3]> = read.moves.iter().filter(|m| !m.rapid).map(|m| m.p).collect();
        assert_eq!(strays(&points, &square, 0.2).0, 0);
        // Arc centres given from zero (G90.1) are read as such.
        let abs = crate::gcodein::read("G21 G90 G90.1\nG0 X10 Y0\nG3 X0 Y10 I0 J0\n");
        assert!(abs.moves.iter().all(|m| (m.p[0].hypot(m.p[1]) - 10.0).abs() < 0.02), "{:?}", abs.moves.last());
    }

    #[test]
    fn an_ordinary_cut_says_nothing() {
        let tp = toolpath(&[
            ([10.0, 10.0, 5.0], true),
            ([10.0, 10.0, -3.0], false),
            ([50.0, 10.0, -3.0], false),
            ([50.0, 10.0, 5.0], true),
            ([60.0, 60.0, 5.0], true),
        ]);
        assert!(texts(&tp).is_empty(), "{:?}", texts(&tp));
    }

    #[test]
    fn a_fast_move_through_the_material_is_a_danger() {
        let tp = toolpath(&[([10.0, 10.0, -1.0], false), ([60.0, 10.0, -1.0], true)]);
        let found = texts(&tp);
        assert!(found.iter().any(|(l, t)| *l == Level::Danger && t.contains("fast moves go across")), "{found:?}");
    }

    #[test]
    fn rates_flutes_tabs_and_edges_are_looked_at() {
        let mut tp = toolpath(&[([10.0, 10.0, -12.0], false), ([130.0, 10.0, -12.0], false)]);
        tp.op.tool.feed = 0.0;
        tp.op.tool.flute_length = 10.0;
        tp.op.tabs = true;
        tp.op.tab_thickness = 0.5;
        tp.op.tool.pass_depth = 13.0;
        let found = texts(&tp);
        for part in ["rate is 0", "shank or the holder", "tabs are", "outside the material", "twice the tool's diameter"] {
            assert!(found.iter().any(|(_, t)| t.contains(part)), "{part}: {found:?}");
        }
        // A little into the board is how parts come free; more is said.
        let just = toolpath(&[([10.0, 10.0, -18.5], false), ([20.0, 10.0, -18.5], false)]);
        assert!(!texts(&just).iter().any(|(_, t)| t.contains("past the bottom")));
        let far = toolpath(&[([10.0, 10.0, -20.0], false), ([20.0, 10.0, -20.0], false)]);
        assert!(texts(&far).iter().any(|(_, t)| t.contains("past the bottom")));
    }

    /// A square 30 wide carved with a 60 degree V-bit 12 wide, whose cone is 10.39 high: left to
    /// its width the carving goes 15 / tan 30 = 25.98 deep.
    fn carving(thickness: f64, flat_depth: f64) -> (Toolpath, Job) {
        let mut tp = toolpath(&[]);
        let tool = toolpath::default_tools().into_iter().find(|t| t.metric && t.kind == ToolKind::VBit && t.dia == 12.0).unwrap();
        let shapes = vec![crate::geom::Path::closed(crate::geom::rect([50.0, 50.0], 30.0, 30.0, 0.0))];
        tp.op = toolpath::blank_op(OpKind::VCarve, "Carving".into(), tool, 0.0, shapes);
        tp.op.flat_depth = flat_depth;
        let size = toolpath::JobSize { width: 100.0, height: 100.0, thickness };
        tp.moves = std::sync::Arc::new(toolpath::generate(&tp.op, machine(), &size, None).unwrap());
        (tp, Job { thickness, ..job() })
    }

    #[test]
    fn a_carving_held_by_its_material_or_deeper_than_its_bit_s_point_is_told() {
        let said = |thickness: f64, flat_depth: f64| -> Vec<String> {
            let (tp, job) = carving(thickness, flat_depth);
            let about = |f: &Finding| f.level == Level::Check && (f.text.contains("limited") || f.text.contains("point of the bit"));
            check_toolpath(&tp, &job, &machine()).into_iter().filter(about).map(|f| f.text).collect()
        };
        // Held at the bottom of 18 mm, which is below the 10.39 of the cone: both are said.
        let both = said(18.0, 0.0);
        assert!(both.len() == 2 && both[0].contains("limited to 18.0 mm") && both[0].contains("not thick enough"), "{both:?}");
        assert!(both[1].contains("goes 18.0 mm deep") && both[1].contains("(10.3923 mm)") && both[1].contains("straight part"), "{both:?}");
        // In thin material the point is never passed.
        let by_material = said(6.0, 0.0);
        assert!(by_material.len() == 1 && by_material[0].contains("limited to 6.0 mm"), "{by_material:?}");
        // In material thick enough, only the bit's point is told of.
        let below_point = said(40.0, 0.0);
        assert!(below_point.len() == 1 && below_point[0].contains("point of the bit"), "{below_point:?}");
        // A flat depth the person asked for is theirs: nothing to tell.
        assert!(said(18.0, 3.0).is_empty());
        // Nor does such a carving ever go through the material.
        let (tp, job) = carving(6.0, 0.0);
        assert!(!check_toolpath(&tp, &job, &machine()).iter().any(|f| f.text.contains("past the bottom")));
    }

    #[test]
    fn the_clearance_and_home_heights_are_looked_at() {
        let tp = toolpath(&[([10.0, 10.0, -1.0], false), ([20.0, 10.0, -1.0], false)]);
        let low = toolpath::Machine { safe_z: 0.0, home: [0.0, 0.0, -1.0], ..machine() };
        let found: Vec<String> = check_toolpath(&tp, &job(), &low).into_iter().map(|f| f.text).collect();
        assert!(
            found.iter().any(|t| t.contains("clearance height is at or below"))
                && found.iter().any(|t| t.contains("home position is lower")),
            "{found:?}"
        );
    }
}
