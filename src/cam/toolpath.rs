//! Cutting paths: turns shapes and the 3D model into machine moves, and moves into G-code.

use crate::arcs::{fit_arcs, Step};
use crate::geom::{bbox, inside_even_odd, signed_area, Field, Path, P};
use crate::relief::{tool_surface, Grid, ToolKind};
use serde::{Deserialize, Serialize};
use std::fmt::Write;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tool {
    pub name: String,
    pub kind: ToolKind,
    pub dia: f64,
    pub angle: f64,
    pub pass_depth: f64,
    pub stepover: f64,
    pub feed: f64,
    pub plunge: f64,
    pub rpm: f64,
    /// Show the rates per second. They are kept per minute whichever is shown.
    #[serde(default)]
    pub per_second: bool,
    /// The unit this tool's numbers are in.
    #[serde(default)]
    pub metric: bool,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub number: u32,
    /// A pattern its name is made from, with fields in braces ({kind}, {dia}, {unit}, {angle},
    /// {number}, {flute_length}) and its own variables; empty for a name typed as it is.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name_format: String,
    /// Its own variables for the name, one `name = value` a line (maker, coating, up or down cut).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name_values: String,
    /// Its own rates for some materials, kept with it: chosen again with the material.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub for_materials: Vec<crate::rates::MaterialRates>,
    /// How deep the tool can cut before its shank or holder would rub. 0 when not given.
    #[serde(default)]
    pub flute_length: f64,
    /// The group it's kept in in the tool list, if any ("New Group" at first, then tools
    /// dragged onto it).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub group: String,
    /// The stepover a V-carve clears with between passes, in the tool's unit; 0 for none. A
    /// tool keeps it beside the usual stepover (falling back to the stepover when it is 0), and a saved tool
    /// writes it just after its name (0.794 for a 3.175 mm V-bit whose stepover is 0.133).
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub clear_step: f64,
}

fn is_zero_f64(v: &f64) -> bool {
    *v == 0.0
}

impl ToolKind {
    pub fn name(self) -> &'static str {
        match self {
            ToolKind::EndMill => crate::i18n::tr("End Mill"),
            ToolKind::BallNose => crate::i18n::tr("Ball Nose"),
            ToolKind::VBit => crate::i18n::tr("V-Bit"),
            ToolKind::Drill => crate::i18n::tr("Drill"),
            ToolKind::Engraving => crate::i18n::tr("Engraving"),
        }
    }
}

impl Tool {
    pub fn label(&self) -> String {
        let unit = if self.metric { "mm" } else { crate::i18n::tr("inch") };
        let kind = self.kind.name();
        match self.kind {
            ToolKind::VBit | ToolKind::Engraving => format!("{kind} ({:.0} deg {} {unit})", self.angle, trim(self.dia)),
            _ => format!("{kind} ({} {unit})", trim(self.dia)),
        }
    }

    /// Its name made from its pattern: its own fields and variables filled in, others left as
    /// written. None without a pattern.
    pub fn name_from_pattern(&self) -> Option<String> {
        if self.name_format.trim().is_empty() {
            return None;
        }
        let unit = if self.metric { "mm" } else { crate::i18n::tr("inch") };
        let own: Vec<(String, String)> = self
            .name_values
            .lines()
            .filter_map(|l| l.split_once('='))
            .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
            .filter(|(k, _)| !k.is_empty())
            .collect();
        let value = |field: &str| -> Option<String> {
            Some(match field {
                "kind" => self.kind.name().to_string(),
                "dia" => trim(self.dia),
                "unit" => unit.to_string(),
                "angle" => trim(self.angle),
                "number" => self.number.to_string(),
                "flute_length" => trim(self.flute_length),
                other => own.iter().find(|(k, _)| k == other)?.1.clone(),
            })
        };
        Some(crate::formula::filled(&self.name_format, "{", "}", &value).trim().to_string())
    }

    /// Whether two tools are the same cutter: kind, diameter, angle and units. Every place that
    /// asks whether toolpaths share a tool (groups, merging, copies, tool changes) asks this.
    pub fn same_cutter(&self, other: &Tool) -> bool {
        self.kind == other.kind
            && self.metric == other.metric
            && (self.dia - other.dia).abs() < crate::geom::NEAR
            && (self.angle - other.angle).abs() < crate::geom::NEAR
    }

    /// The same tool with its numbers in millimetres or in inches.
    pub fn in_units(&self, metric: bool) -> Tool {
        let mut t = self.clone();
        if self.metric != metric {
            let k = if metric { 25.4 } else { 1.0 / 25.4 };
            t.dia *= k;
            t.pass_depth *= k;
            t.flute_length *= k;
            t.clear_step *= k;
            t.feed *= k;
            t.plunge *= k;
            for r in &mut t.for_materials {
                (r.feed, r.plunge, r.pass_depth) = (r.feed * k, r.plunge * k, r.pass_depth * k);
            }
            t.metric = metric;
        }
        t
    }
}

pub fn trim(v: f64) -> String {
    let s = format!("{v:.4}");
    let s = s.trim_end_matches('0');
    if s.ends_with('.') {
        format!("{s}0")
    } else {
        s.to_string()
    }
}

pub fn default_tools() -> Vec<Tool> {
    let t = |kind, dia: f64, angle, pass_depth, stepover, feed, plunge, metric: bool, number| {
        let mut tool = Tool {
            per_second: false,
            name: String::new(),
            kind,
            dia,
            angle,
            pass_depth,
            stepover,
            feed,
            plunge,
            rpm: 18000.0,
            metric,
            notes: String::new(),
            number,
            flute_length: 0.0,
            for_materials: Vec::new(),
            name_format: String::new(),
            name_values: String::new(),
            group: String::new(),
            clear_step: 0.0,
        };
        tool.name = tool.label();
        tool
    };
    use ToolKind::*;
    vec![
        t(EndMill, 0.125, 0.0, 0.0625, 0.4, 60.0, 20.0, false, 1),
        t(EndMill, 0.25, 0.0, 0.125, 0.4, 100.0, 30.0, false, 2),
        t(EndMill, 0.5, 0.0, 0.25, 0.4, 120.0, 30.0, false, 3),
        t(BallNose, 0.0625, 0.0, 0.0625, 0.1, 60.0, 20.0, false, 4),
        t(BallNose, 0.125, 0.0, 0.125, 0.1, 100.0, 30.0, false, 5),
        t(BallNose, 0.25, 0.0, 0.25, 0.15, 120.0, 30.0, false, 6),
        t(VBit, 0.5, 60.0, 0.125, 0.1, 80.0, 30.0, false, 7),
        t(VBit, 1.25, 90.0, 0.25, 0.04, 80.0, 30.0, false, 8),
        t(Engraving, 0.02, 90.0, 0.05, 0.5, 60.0, 20.0, false, 9),
        t(Drill, 0.25, 0.0, 0.25, 1.0, 30.0, 15.0, false, 10),
        t(EndMill, 2.0, 0.0, 2.0, 0.4, 1500.0, 500.0, true, 11),
        t(EndMill, 3.0, 0.0, 3.0, 0.4, 2000.0, 600.0, true, 12),
        t(EndMill, 6.0, 0.0, 6.0, 0.4, 2500.0, 800.0, true, 13),
        t(EndMill, 12.0, 0.0, 6.0, 0.4, 3000.0, 800.0, true, 14),
        t(BallNose, 3.0, 0.0, 3.0, 0.1, 2000.0, 600.0, true, 15),
        t(BallNose, 6.0, 0.0, 6.0, 0.15, 2500.0, 800.0, true, 16),
        t(VBit, 12.0, 60.0, 3.0, 0.1, 2000.0, 600.0, true, 17),
        t(VBit, 25.0, 90.0, 6.0, 0.04, 2000.0, 600.0, true, 18),
        t(Drill, 6.0, 0.0, 6.0, 1.0, 800.0, 400.0, true, 19),
    ]
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum OpKind {
    Profile,
    Pocket,
    Drill,
    Engrave,
    VCarve,
    Rough3D,
    Finish3D,
    Prism,
    Texture,
    Moulding,
    Flute,
    Chamfer,
    Thread,
    Photo,
}

impl OpKind {
    pub fn title(self) -> &'static str {
        match self {
            OpKind::Profile => crate::i18n::tr("Profile cut"),
            OpKind::Pocket => crate::i18n::tr("Pocket"),
            OpKind::Drill => crate::i18n::tr("Drilling"),
            OpKind::Engrave => crate::i18n::tr("Quick engrave"),
            OpKind::VCarve => crate::i18n::tr("V-carve"),
            OpKind::Rough3D => crate::i18n::tr("3D roughing"),
            OpKind::Finish3D => crate::i18n::tr("3D finishing"),
            OpKind::Prism => crate::i18n::tr("Prism carve"),
            OpKind::Texture => crate::i18n::tr("Texture"),
            OpKind::Moulding => crate::i18n::tr("Moulding"),
            OpKind::Flute => crate::i18n::tr("Fluting"),
            OpKind::Chamfer => crate::i18n::tr("Chamfer"),
            OpKind::Thread => crate::i18n::tr("Thread milling"),
            OpKind::Photo => crate::i18n::tr("Photo V-carve"),
        }
    }
    pub fn base_name(self) -> &'static str {
        match self {
            OpKind::Profile => crate::i18n::tr("Profile"),
            OpKind::Pocket => crate::i18n::tr("Pocket"),
            OpKind::Drill => crate::i18n::tr("Drill"),
            OpKind::Engrave => crate::i18n::tr("Quick Engrave"),
            OpKind::VCarve => crate::i18n::tr("V-Carve"),
            OpKind::Rough3D => crate::i18n::tr("3D Roughing"),
            OpKind::Finish3D => crate::i18n::tr("3D Finish"),
            OpKind::Prism => crate::i18n::tr("Prism Carve"),
            OpKind::Texture => crate::i18n::tr("Texture"),
            OpKind::Moulding => crate::i18n::tr("Swept Profile"),
            OpKind::Flute => crate::i18n::tr("Flute"),
            OpKind::Chamfer => crate::i18n::tr("Chamfer"),
            OpKind::Thread => crate::i18n::tr("Thread"),
            OpKind::Photo => crate::i18n::tr("Photo"),
        }
    }
    pub fn uses_model(self) -> bool {
        matches!(self, OpKind::Rough3D | OpKind::Finish3D)
    }
}

/// How the tool gets down into the cut.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum RampKind {
    /// In one long slope along the path.
    #[default]
    Smooth,
    /// Forward and back along the path until down.
    ZigZag,
    /// Sloping all the way around a closed shape.
    Spiral,
}

/// Where a closed shape's cut begins.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum StartAt {
    #[default]
    Keep,
    Optimize,
    /// The point nearest one of the eight places around the shape's box: 0 is top left, then clockwise.
    Near(u8),
}

/// The ways of ordering shapes to try. With several, the one with the shortest travel wins.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct OrderChoices {
    pub selection: bool,
    pub left_to_right: bool,
    pub bottom_to_top: bool,
    pub grid: bool,
    pub shortest: bool,
}

impl Default for OrderChoices {
    fn default() -> Self {
        OrderChoices { selection: false, left_to_right: true, bottom_to_top: true, grid: true, shortest: false }
    }
}

/// Choosing shapes by what they are, rather than by clicking them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VectorFilter {
    pub open: bool,
    pub closed: bool,
    pub only_circles: bool,
    /// 0 every circle, 1 those matching the tool, 2 those matching `diameter`.
    pub circle_match: u8,
    pub diameter: f64,
    pub tolerance: f64,
    pub visible_layers: bool,
    pub layers: Vec<usize>,
    /// Applied again each time the toolpath is calculated.
    pub associate: bool,
}

impl Default for VectorFilter {
    fn default() -> Self {
        VectorFilter {
            open: false,
            closed: false,
            only_circles: false,
            circle_match: 0,
            diameter: 0.0,
            tolerance: 0.004,
            visible_layers: true,
            layers: Vec::new(),
            associate: false,
        }
    }
}

/// Which ends of a flute taper in depth.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum FluteEnds {
    #[default]
    Both,
    Start,
    End,
}

fn default_flute_ramp() -> f64 {
    25.0
}

fn default_chamfer_width() -> f64 {
    0.1
}

fn default_ramp_angle() -> f64 {
    20.0
}

fn yes() -> bool {
    true
}

fn one() -> usize {
    1
}

fn default_lead_sweep() -> f64 {
    90.0
}

fn default_lead_angle() -> f64 {
    90.0
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Side {
    Outside,
    Inside,
    On,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Boundary {
    #[default]
    Model,
    Material,
    Selected,
}

/// When a clean-up pass around the shape runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum ProfilePass {
    #[default]
    Last,
    First,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Order {
    AsDrawn,
    LeftToRight,
    Nearest,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Op {
    /// Depth of each pass when set by hand, deepest last. Empty uses the tool's pass depth.
    #[serde(default)]
    pub passes: Vec<f64>,
    #[serde(default)]
    pub ramp_kind: RampKind,
    /// Going down along the lead in, rather than along the cut.
    #[serde(default)]
    pub ramp_on_lead: bool,
    /// The ramp's length comes from its angle and the depth of the pass.
    #[serde(default)]
    pub ramp_by_angle: bool,
    #[serde(default = "default_ramp_angle")]
    pub ramp_angle: f64,
    /// The longest a ramp set by its angle may be; 0 for no limit.
    #[serde(default)]
    pub ramp_angle_limit: f64,
    /// A lead along an arc rather than a straight line.
    #[serde(default)]
    pub lead_circular: bool,
    /// A straight lead's angle to the cut: 90 comes in square.
    #[serde(default = "default_lead_angle")]
    pub lead_angle: f64,
    #[serde(default)]
    pub lead_radius: f64,
    #[serde(default)]
    pub lead_out: bool,
    /// How far a closed cut runs on past where it began.
    #[serde(default)]
    pub overcut: f64,
    /// When set, these decide the order of the shapes instead of `order`.
    #[serde(default)]
    pub order_choices: Option<OrderChoices>,
    #[serde(default)]
    pub start_at: StartAt,
    /// Outside corners stay square rather than following the tool's roundness.
    #[serde(default)]
    pub sharp_corners: bool,
    /// Filters that choose this toolpath's shapes again each time it is calculated.
    #[serde(default)]
    pub selector: Option<VectorFilter>,
    /// How much of a flute's length is spent ramping, in percent.
    #[serde(default = "default_flute_ramp")]
    pub flute_ramp: f64,
    #[serde(default)]
    pub flute_ends: FluteEnds,
    #[serde(default = "default_chamfer_width")]
    pub chamfer_width: f64,
    /// Photo V-carve: the picture carved, and where it sits on the job.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photo: Option<crate::photo::PhotoSource>,
    pub kind: OpKind,
    pub name: String,
    pub tool: Tool,
    pub start_depth: f64,
    pub cut_depth: f64,
    pub side: Side,
    pub climb: bool,
    pub allowance: f64,
    pub last_pass: bool,
    pub last_allowance: f64,
    pub last_reverse: bool,
    pub tabs: bool,
    pub tab_length: f64,
    pub tab_thickness: f64,
    pub tab_count: usize,
    /// A pocket's next depth starts without lifting when the way there runs through what the
    /// depth above has just cleared: across at that depth, then down.
    #[serde(default)]
    pub fewer_lifts: bool,
    /// Thread milling: how far the thread rises in one turn.
    #[serde(default)]
    pub thread_pitch: f64,
    /// A thread inside a hole (a nut) rather than round a post (a bolt).
    #[serde(default = "yes")]
    pub thread_inside: bool,
    /// How deep the thread is cut, across; 0 for the usual 60 degree thread's, 0.6134 of the pitch.
    #[serde(default)]
    pub thread_depth: f64,
    /// Passes across the thread's depth, sharing it evenly.
    #[serde(default = "one")]
    pub thread_passes: usize,
    /// A left-hand thread, rather than the usual right-hand one.
    #[serde(default)]
    pub thread_left: bool,
    /// A chamfer goes round each closed edge the way `climb` says (as a profile outside an outer
    /// edge, inside a hole), rather than the way it was drawn.
    #[serde(default)]
    pub chamfer_direction: bool,
    /// 3D roughing by levels clears each separate region down to the bottom before the next one,
    /// rather than every region at one level before the next level.
    #[serde(default)]
    pub depth_first: bool,
    /// Tabs spread evenly are moved off corners and curves, onto the nearest straight side.
    #[serde(default)]
    pub tabs_off_corners: bool,
    /// Where the tabs were put on the drawing, kept with each shape: each tab is centred on the loop at the point nearest one of these.
    /// None: `tab_count` tabs evenly spaced.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tab_spots: Vec<P>,
    pub ramp: bool,
    pub ramp_distance: f64,
    pub lead: bool,
    pub lead_distance: f64,
    /// A circular lead set by how far round it turns (`lead_sweep`, in degrees, at most a
    /// quarter turn) rather than by its length.
    #[serde(default)]
    pub lead_by_angle: bool,
    #[serde(default = "default_lead_sweep")]
    pub lead_sweep: f64,
    pub order: Order,
    pub start_mid_span: bool,
    pub project: bool,
    pub raster: bool,
    pub flat_depth: f64,
    pub peck: bool,
    pub raster_along_x: bool,
    pub paths: Vec<Path>,
    /// A larger tool that clears the area first.
    #[serde(default)]
    pub clearance_tool: Option<Tool>,
    /// Smaller clearing tools after that one, largest first: each clears only where the one
    /// before it couldn't reach, and the toolpath's own tool only where the last couldn't.
    #[serde(default)]
    pub more_clearance: Vec<Tool>,
    /// Only cut around the wall: a larger tool has already cleared the rest.
    #[serde(default)]
    pub rest_only: bool,
    /// Clear the pocket adaptively: the cutter never takes more than its stepover's width
    /// (`adaptive_paths`). From other CAM programs.
    #[serde(default)]
    pub adaptive: bool,
    #[serde(default)]
    pub raster_angle: f64,
    #[serde(default)]
    pub profile_pass: ProfilePass,
    /// What's left for the last pass, when passes are worked out for a new depth.
    #[serde(default)]
    pub last_thickness: f64,
    /// Passes keep to the tool's pass depth, with a shorter last one, rather than being shared evenly.
    #[serde(default)]
    pub keep_exact: bool,
    /// Open lines are cut there and back, one pass each way, without lifting.
    #[serde(default)]
    pub zigzag_open: bool,
    /// Open lines may be cut from either end, whichever is nearer the tool, rather than the way
    /// they were drawn. Burin's own extra, off at first.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub open_either_way: bool,
    /// A moulding finds its profile among its shapes (`moulding_parts`) instead of taking the
    /// last one picked. Burin's own extra: on for new mouldings, off for those read from files.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub moulding_auto: bool,
    /// How much further from the walls raster rows stop, when an outline pass cleans up after them.
    #[serde(default)]
    pub raster_allowance: f64,
    /// A second set of raster rows, at the angle + 90 degrees, after the first (`_pkpdDo2ndRaster`).
    #[serde(default)]
    pub raster_second: bool,
    /// V-Carve with an end mill: clear the flat inside the first ring as well, a ring every stepover
    /// until nothing is left, as F-Engrave's clean-up does. Off at first.
    #[serde(default)]
    pub clear_flat: bool,
    /// Absolute stepover; 0 uses the tool's own.
    #[serde(default)]
    pub stepover: f64,
    #[serde(default)]
    pub retract_gap: f64,
    #[serde(default)]
    pub retract_to_start: bool,
    #[serde(default)]
    pub dwell: f64,
    #[serde(default)]
    pub fill: bool,
    #[serde(default)]
    pub hatch: bool,
    #[serde(default)]
    pub cross_hatch: bool,
    #[serde(default)]
    pub boundary: Boundary,
    #[serde(default)]
    pub boundary_offset: f64,
    /// Roughing: slice in levels rather than one pass along the surface.
    #[serde(default)]
    pub z_level: bool,
    #[serde(default)]
    pub tex_cut: [f64; 2],
    #[serde(default)]
    pub tex_length: [f64; 2],
    #[serde(default)]
    pub tex_variation: f64,
    #[serde(default)]
    pub gap: f64,
    /// The shapes this path was made from.
    #[serde(default)]
    pub source: Vec<u64>,
    /// Made by merging other toolpaths: its moves are all there is, and it can't be worked out again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub merged: bool,
    /// The person's notes about this toolpath.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
    /// Sums the depths were typed as, worked out again when the document's variables change: the start depth, cut depth,
    /// allowance and flat depth each keep their formula.
    #[serde(default, skip_serializing_if = "crate::toolpath::Formulas::is_empty")]
    pub formulas: Formulas,
    /// Read from another program's machine file: its moves are all there is.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub imported: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Move {
    pub p: [f64; 3],
    pub rapid: bool,
    /// A join: cutting speed from one cut to the next without lifting, marked
    /// as such (every one in the saved jobs goes across at
    /// one depth between two cuts).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub join: bool,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Machine {
    pub safe_z: f64,
    pub home: [f64; 3],
    /// Fast moves come down to this height above the material before cutting.
    #[serde(default = "default_plunge_gap")]
    pub plunge_gap: f64,
    /// Space left above the model's highest point.
    #[serde(default)]
    pub gap_above: f64,
    /// When set, the model sits this far above the bottom of the material instead.
    #[serde(default)]
    pub gap_below: Option<f64>,
}

fn default_plunge_gap() -> f64 {
    0.2
}

impl Machine {
    /// Where the model's height 0 sits, as a distance below the material's top.
    pub fn model_top(&self, thickness: f64, highest: f64) -> f64 {
        match self.gap_below {
            Some(gap) => thickness - gap,
            None => highest + self.gap_above,
        }
    }
}

/// How many depth passes a cut takes.
pub fn pass_count(start: f64, cut: f64, pass_depth: f64) -> usize {
    passes_for(cut - start, pass_depth, false).len()
}

/// A single pass does if the tool's pass depth reaches this far past the depth.
const ONE_PASS_MARGIN: f64 = 1.01;
/// Keeping exactly to the pass depth only adds a shorter pass if what's left is over this share of it.
const EXACT_LEFT_OVER: f64 = 0.01;
/// Sharing evenly only adds a pass if what's left is over this share of the pass depth.
const EVEN_LEFT_OVER: f64 = 0.1;
/// Two passes this close are the same one.
const SAME_PASS: f64 = 1e-5;
/// Below this a pass depth means nothing, and counting by it would never end.
const SMALLEST_PASS: f64 = 1e-6;

/// The depth of each pass, shallowest first, for a total depth and the tool's pass depth.
pub fn passes_for(total: f64, step: f64, keep_exact: bool) -> Vec<f64> {
    if step < SMALLEST_PASS || step * ONE_PASS_MARGIN >= total {
        return vec![total];
    }
    let mut count = (total / step) as usize;
    let left = total - count as f64 * step;
    if keep_exact && left > step * EXACT_LEFT_OVER {
        let mut out = Vec::with_capacity(count + 1);
        let mut at = step;
        while total > at {
            out.push(at);
            at += step;
        }
        out.push(total);
        return out;
    }
    if left > step * EVEN_LEFT_OVER {
        count += 1;
    }
    let count = count.max(1);
    let each = total / count as f64;
    (1..=count).map(|i| i as f64 * each).collect()
}

/// As `passes_for`, with a set thickness left for the last pass. What comes before it is shared evenly.
pub fn passes_with_last(total: f64, step: f64, last: f64) -> Vec<f64> {
    if last <= 0.0 {
        return passes_for(total, step, false);
    }
    let rest = total - last;
    // A last pass as thick as the whole cut leaves nothing before it: one pass. A list
    // starting with a pass at no depth at all would be wrong: the saved jobs never cut there, and
    // a pass at the start depth removes nothing.
    if rest < SAME_PASS {
        return vec![total];
    }
    let mut out = passes_for(rest, step, false);
    if out.last().is_none_or(|d| (d - total).abs() >= SAME_PASS) {
        out.push(total);
    }
    out
}

/// How far a pass may be off the cut depth and still count as reaching it.
const PASS_CHECK: f64 = 1e-4;

/// The depth of each pass, shallowest first, as positive numbers.
pub fn pass_list(op: &Op) -> Vec<f64> {
    // Hand-set passes only hold for the depth they were set for.
    if op.passes.last().is_some_and(|d| (d - op.cut_depth).abs() < PASS_CHECK) {
        return op.passes.clone();
    }
    let total = op.cut_depth - op.start_depth;
    let passes = if op.last_thickness > 0.0 {
        passes_with_last(total, op.tool.pass_depth, op.last_thickness)
    } else {
        passes_for(total, op.tool.pass_depth, op.keep_exact)
    };
    passes.into_iter().map(|d| op.start_depth + d).collect()
}

fn depths(op: &Op) -> Vec<f64> {
    pass_list(op).into_iter().map(|d| -d).collect()
}

/// How far below the material's top these moves really go.
pub fn deepest_move(moves: &[Move]) -> f64 {
    moves.iter().filter(|m| !m.rapid).map(|m| -m.p[2]).fold(0.0, f64::max)
}

/// How far below the material's top this toolpath goes; 0 when that depends on a 3D model.
pub fn deepest_cut(op: &Op) -> f64 {
    match op.kind {
        OpKind::Rough3D | OpKind::Finish3D | OpKind::Moulding => 0.0,
        OpKind::VCarve => op.start_depth + op.flat_depth,
        OpKind::Chamfer => op.start_depth + chamfer_depth(op),
        OpKind::Texture => op.start_depth + op.tex_cut[1],
        _ => op.cut_depth.max(op.passes.iter().copied().fold(0.0, f64::max)),
    }
}

struct Emit<'a> {
    moves: Vec<Move>,
    m: Machine,
    /// Added to the cutting height when the path follows the 3D model.
    project: Option<&'a Grid>,
    top: f64,
    /// Closer than this counts as the same spot.
    same_spot: f64,
}

/// A thousandth of a millimetre.
pub const SAME_SPOT_MM: f64 = 0.001;

impl Emit<'_> {
    fn z_at(&self, x: f64, y: f64, z: f64) -> f64 {
        match self.project {
            Some(g) => z + g.sample(x, y) as f64 - self.top,
            None => z,
        }
    }
    fn last(&self) -> [f64; 3] {
        self.moves.last().map_or(self.m.home, |m| m.p)
    }
    fn rapid(&mut self, p: [f64; 3]) {
        self.moves.push(Move { p, rapid: true, join: false });
    }
    fn feed(&mut self, x: f64, y: f64, z: f64) {
        let z = self.z_at(x, y, z);
        self.moves.push(Move { p: [x, y, z], rapid: false, join: false });
    }
    /// From one cut to the next at cutting speed without lifting: a join.
    fn join(&mut self, x: f64, y: f64, z: f64) {
        self.feed(x, y, z);
        if let Some(m) = self.moves.last_mut() {
            m.join = true;
        }
    }
    fn retract(&mut self) {
        let l = self.last();
        if l[2] < self.m.safe_z {
            self.rapid([l[0], l[1], self.m.safe_z]);
        }
    }
    /// Lifts, travels, and comes down to the start of a cut.
    fn go_to(&mut self, x: f64, y: f64, z: f64) {
        // Already in the material right there: straight on down, with no need to lift.
        let l = self.last();
        if l[2] < self.m.safe_z && (l[0] - x).hypot(l[1] - y) < self.same_spot {
            if (l[2] - z).abs() > self.same_spot {
                self.feed(x, y, z);
            }
            return;
        }
        self.retract();
        let safe = self.m.safe_z;
        self.rapid([x, y, safe]);
        let near = self.z_at(x, y, 0.0) + self.m.plunge_gap;
        if near < safe && near > self.z_at(x, y, z) {
            self.rapid([x, y, near]);
        }
        self.feed(x, y, z);
    }
}

fn segments_meet(a: P, b: P, c: P, d: P) -> bool {
    let side = |p: P, q: P, r: P| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
    (side(a, b, c) > 0.0) != (side(a, b, d) > 0.0) && (side(c, d, a) > 0.0) != (side(c, d, b) > 0.0)
}

fn curves_within(a: &Path, b: &Path, limit: f64) -> bool {
    let spans = |p: &Path| -> Vec<(P, P)> { (0..p.pts.len()).map(|i| (p.pts[i], p.pts[(i + 1) % p.pts.len()])).collect() };
    let (sa, sb) = (spans(a), spans(b));
    a.pts.iter().any(|q| distance_to_path(*q, b) < limit)
        || b.pts.iter().any(|q| distance_to_path(*q, a) < limit)
        || sa.iter().any(|s| sb.iter().any(|r| segments_meet(s.0, s.1, r.0, r.1)))
}

/// Sorts closed shapes into sets that can be worked out on their own, each on a grid fitting just
/// that set, so a small hole on a big sheet isn't lost between the grid's points. Shapes go together
/// when their lines come within `reach`; with `nested`, also when one lies inside the other.
fn regions(paths: &[Path], reach: f64, nested: bool) -> Vec<Vec<usize>> {
    let closed: Vec<usize> = (0..paths.len()).filter(|i| paths[*i].closed && paths[*i].pts.len() >= 3).collect();
    let boxes: Vec<Option<(P, P)>> = closed.iter().map(|i| bbox([&paths[*i]])).collect();
    let mut set: Vec<usize> = (0..closed.len()).collect();
    fn root(set: &mut [usize], mut k: usize) -> usize {
        while set[k] != k {
            set[k] = set[set[k]];
            k = set[k];
        }
        k
    }
    for i in 0..closed.len() {
        for j in i + 1..closed.len() {
            let (Some(a), Some(b)) = (boxes[i], boxes[j]) else { continue };
            let apart = a.0[0] > b.1[0] + reach || b.0[0] > a.1[0] + reach || a.0[1] > b.1[1] + reach || b.0[1] > a.1[1] + reach;
            if apart {
                continue;
            }
            let (ri, rj) = (root(&mut set, i), root(&mut set, j));
            if ri == rj {
                continue;
            }
            let (a_path, b_path) = (&paths[closed[i]], &paths[closed[j]]);
            let inside = nested
                && (inside_even_odd(std::slice::from_ref(a_path), b_path.pts[0])
                    || inside_even_odd(std::slice::from_ref(b_path), a_path.pts[0]));
            if inside || curves_within(a_path, b_path, reach) {
                set[ri] = rj;
            }
        }
    }
    let mut groups: Vec<(usize, Vec<usize>)> = Vec::new();
    for (k, &c) in closed.iter().enumerate() {
        let r = root(&mut set, k);
        match groups.iter_mut().find(|g| g.0 == r) {
            Some(g) => g.1.push(c),
            None => groups.push((r, vec![c])),
        }
    }
    groups.into_iter().map(|g| g.1).collect()
}

/// The height a peck drill stops at each time, shallowest first.
fn peck_depths(start: f64, cut: f64, step: f64) -> Vec<f64> {
    let depth = cut - start;
    let mut times = ((depth / step + 0.5) as usize).max(1);
    if depth - times as f64 * step > step * PECK_LEFT_OVER {
        times += 1;
    }
    (1..=times).map(|i| -(start + depth * i as f64 / times as f64)).collect()
}

const MOST_RAMP_ANGLE: f64 = 89.0;
const FALLBACK_RAMP_ANGLE: f64 = 45.0;
/// A leg more of zig-zag only if what's left is over this share of one there and back.
const ZIG_LEFT_OVER: f64 = 0.1;
/// How much of a lead a zig-zag on it goes along before it comes back.
const ZIG_ON_LEAD: f64 = 0.95;
/// A peck more only if what's left is over this share of the peck depth.
const PECK_LEFT_OVER: f64 = 0.01;
/// Shapes shorter than this many millimetres aren't ramped, nor passes under 1% of it.
const SHORTEST_RAMP: f64 = 1.0;

/// The point a distance along a route.
fn along(route: &[P], mut s: f64) -> P {
    for w in route.windows(2) {
        let len = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        if s <= len && len > 0.0 {
            let t = s / len;
            return [w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t];
        }
        s -= len;
    }
    *route.last().unwrap_or(&[0.0, 0.0])
}

/// The stretches of a closed loop `total` long the tool stays up over for its tabs, measured from
/// a start `shift` further on than the one they were spaced from (each also a loop before and
/// after, for one across the start).
fn tab_spans(pts: &[P], total: f64, op: &Op, shift: f64) -> Vec<(f64, f64)> {
    let mids: Vec<f64> = if op.tab_spots.is_empty() {
        let even: Vec<f64> = (0..op.tab_count)
            .map(|i| (total * (i as f64 + 0.5) / op.tab_count as f64 - shift).rem_euclid(total.max(crate::geom::NIL)))
            .collect();
        if op.tabs_off_corners {
            off_corners(pts, total, &even, tab_reach(op), op.tool.dia)
        } else {
            even
        }
    } else {
        // The drawing's tabs on this loop: those no further from it than the cut is from its
        // shape, at the place on the loop nearest each.
        let reach = op.tool.dia / 2.0 + op.allowance.abs() + op.last_allowance.abs() + op.tool.dia * 0.01;
        op.tab_spots.iter().filter_map(|spot| nearest_station(pts, *spot).filter(|(_, d)| *d <= reach).map(|(s, _)| s)).collect()
    };
    let mut out = Vec::new();
    for mid in mids {
        for m in [mid - total, mid, mid + total] {
            out.push((m - tab_reach(op) / 2.0, m + tab_reach(op) / 2.0));
        }
    }
    out
}

/// Evenly spaced tab places (`even`, distances round the closed loop `pts`) moved to the nearest
/// place on a straight side, clear of its corners by `clear` and long enough for the tab: a tab
/// on a corner or a curve holds badly and is hard to clean off. Sides that run on in nearly the
/// same direction count as one. A place with no straight side near enough (a circle) stays.
/// Other CAM programs place their tabs this way.
fn off_corners(pts: &[P], total: f64, even: &[f64], tab: f64, clear: f64) -> Vec<f64> {
    let n = pts.len();
    if n < 3 || total <= 0.0 {
        return even.to_vec();
    }
    // The straight stretches: runs of pieces turning less than 3 degrees from one to the next.
    let dir = |i: usize| {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        (b[1] - a[1]).atan2(b[0] - a[0])
    };
    let turn = |i: usize| {
        let d = dir(i) - dir((i + n - 1) % n);
        (d + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI
    };
    let len = |i: usize| (pts[(i + 1) % n][0] - pts[i][0]).hypot(pts[(i + 1) % n][1] - pts[i][1]);
    let mut start_at = vec![0.0; n + 1];
    for i in 0..n {
        start_at[i + 1] = start_at[i] + len(i);
    }
    let mut good: Vec<(f64, f64)> = Vec::new();
    let mut i = 0;
    while i < n {
        let (from, mut length) = (start_at[i], len(i));
        let mut j = i + 1;
        while j < n && turn(j).abs() < 3f64.to_radians() {
            length += len(j);
            j += 1;
        }
        let (a, b) = (from + clear + tab / 2.0, from + length - clear - tab / 2.0);
        if b >= a {
            good.push((a, b));
        }
        i = j;
    }
    if good.is_empty() {
        return even.to_vec();
    }
    let gap = |a: f64, b: f64| {
        let d = (a - b).rem_euclid(total);
        d.min(total - d)
    };
    let mut placed: Vec<f64> = Vec::new();
    for &want in even {
        // The nearest place on a straight stretch, then whether it's free of the tabs already placed.
        let mut options: Vec<f64> = good.iter().flat_map(|&(a, b)| [want.clamp(a, b), a, b]).collect();
        options.sort_by(|x, y| gap(*x, want).total_cmp(&gap(*y, want)));
        let pick = options
            .into_iter()
            .find(|s| placed.iter().all(|p| gap(*p, *s) > tab * 1.5))
            .filter(|s| gap(*s, want) < total / even.len().max(1) as f64 / 2.0);
        placed.push(pick.unwrap_or(want));
    }
    placed
}

/// `count` tabs on each closed shape, spread evenly along it from its start, as Burin spaces them
/// when none are put by hand: the places to put on the drawing to start from.
pub fn spread_tabs(paths: &[Path], count: usize) -> Vec<P> {
    let mut out = Vec::new();
    for path in paths.iter().filter(|p| p.closed && p.pts.len() >= 3) {
        let mut route = path.pts.clone();
        route.push(path.pts[0]);
        let total: f64 = route.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum();
        out.extend((0..count).map(|i| along(&route, total * (i as f64 + 0.5) / count as f64)));
    }
    out
}

/// Tabs on shapes `before` carried onto the same shapes changed (`after`): each at the same
/// piece of its shape and the same share along it when the shape has as many points as before,
/// else at the same share of the way round it; when the shapes aren't the same number, at the
/// place on them nearest where it was.
pub fn carry_tabs(before: &[Path], after: &[Path], tabs: &[P]) -> Vec<P> {
    let length = |p: &Path| p.segments().map(|(a, b)| (b[0] - a[0]).hypot(b[1] - a[1])).sum::<f64>();
    tabs.iter()
        .map(|spot| {
            // Where it is on the shapes before: which shape, which piece, how far along it.
            let mut best: Option<(f64, usize, usize, f64, f64)> = None;
            for (i, path) in before.iter().enumerate() {
                let mut gone = 0.0;
                for (k, (a, b)) in path.segments().enumerate() {
                    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                    let len2 = dx * dx + dy * dy;
                    let t = if len2 > 0.0 { (((spot[0] - a[0]) * dx + (spot[1] - a[1]) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
                    let d = (a[0] + dx * t - spot[0]).hypot(a[1] + dy * t - spot[1]);
                    if best.is_none_or(|b| d < b.0) {
                        best = Some((d, i, k, t, gone + t * len2.sqrt()));
                    }
                    gone += len2.sqrt();
                }
            }
            let Some((_, i, k, t, gone)) = best else { return *spot };
            match (before.len() == after.len(), before.get(i), after.get(i)) {
                (true, Some(old), Some(new)) if old.pts.len() == new.pts.len() && old.closed == new.closed => {
                    let (a, b) = new.segments().nth(k).unwrap_or((new.pts[0], new.pts[0]));
                    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
                }
                (true, Some(old), Some(new)) => {
                    let share = gone / length(old).max(crate::geom::NIL);
                    let mut route = new.pts.clone();
                    if new.closed {
                        route.push(new.pts[0]);
                    }
                    along(&route, share * length(new))
                }
                _ => nearest_on_paths(after, *spot).map_or(*spot, |(q, _)| q),
            }
        })
        .collect()
}

/// The point of these shapes nearest `at`, and how far it is.
pub fn nearest_on_paths(paths: &[Path], at: P) -> Option<(P, f64)> {
    paths
        .iter()
        .flat_map(|p| p.segments())
        .map(|(a, b)| {
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let len2 = dx * dx + dy * dy;
            let t = if len2 > 0.0 { (((at[0] - a[0]) * dx + (at[1] - a[1]) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
            let q = [a[0] + dx * t, a[1] + dy * t];
            (q, (q[0] - at[0]).hypot(q[1] - at[1]))
        })
        .min_by(|x, y| x.1.total_cmp(&y.1))
}

/// Whether a toolpath leaves tabs on its loops: some counted, or some put on the drawing.
fn tabs_wanted(op: &Op) -> bool {
    op.tab_count > 0 || !op.tab_spots.is_empty()
}

/// How far along a closed loop the place nearest `spot` is, and how far that place is from it.
fn nearest_station(pts: &[P], spot: P) -> Option<(f64, f64)> {
    let n = pts.len();
    let mut acc = 0.0;
    let mut best: Option<(f64, f64)> = None;
    for k in 0..n {
        let (a, b) = (pts[k], pts[(k + 1) % n]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len2 = dx * dx + dy * dy;
        let t = if len2 > 0.0 { (((spot[0] - a[0]) * dx + (spot[1] - a[1]) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
        let d = (a[0] + dx * t - spot[0]).hypot(a[1] + dy * t - spot[1]);
        if best.is_none_or(|(_, bd)| d < bd) {
            best = Some((acc + t * len2.sqrt(), d));
        }
        acc += len2.sqrt();
    }
    best
}

/// A closed loop started `s` along it from its first point (the point put in there).
fn restart_at(pts: &[P], s: f64) -> Vec<P> {
    let n = pts.len();
    let mut acc = 0.0;
    for k in 0..n {
        let (a, b) = (pts[k], pts[(k + 1) % n]);
        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        if acc + len >= s && len > 0.0 {
            let t = ((s - acc) / len).clamp(0.0, 1.0);
            let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            let near = |q: P| (q[0] - p[0]).hypot(q[1] - p[1]) < crate::geom::SAME;
            let first = if near(a) { k } else { (k + 1) % n };
            let mut out: Vec<P> = Vec::with_capacity(n + 1);
            if !near(a) && !near(b) {
                out.push(p);
            }
            out.extend((0..n).map(|j| pts[(first + j) % n]));
            return out;
        }
        acc += len;
    }
    pts.to_vec()
}

/// The route's points from its start up to `s` along it, ending at that place.
fn route_to(route: &[P], s: f64) -> Vec<(P, f64)> {
    let mut out = vec![(route[0], 0.0)];
    let mut acc = 0.0;
    for w in route.windows(2) {
        let len = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        if acc + len >= s {
            out.push((along(route, s), s));
            return out;
        }
        acc += len;
        out.push((w[1], acc));
    }
    out
}

/// Starts a closed loop at the one of its points nearest to where the tool is.
fn start_near(pts: &mut Vec<P>, at: P) {
    let far = |p: P| (p[0] - at[0]).hypot(p[1] - at[1]);
    // A round loop's nodes are its quarter points: a circle, and its offset,
    // are kept as four arcs, and the start is picked among the spans' starts (the first nearest).
    if let Some((c, r)) = round_loop(pts) {
        let quarters = [[c[0] + r, c[1]], [c[0], c[1] + r], [c[0] - r, c[1]], [c[0], c[1] - r]];
        if let Some(q) = quarters.into_iter().min_by(|a, b| far(*a).total_cmp(&far(*b))) {
            start_loop_near_point(pts, q);
        }
        return;
    }
    let best = (0..pts.len()).min_by(|a, b| far(pts[*a]).total_cmp(&far(pts[*b])));
    if let Some(best) = best {
        pts.rotate_left(best);
    }
}

/// A pocket's rings at `level`, as exact offsets make them: the outside
/// geometry engine works to half the toolpath's tolerance (`× 0.5`),
/// after each contour is tidied of pieces shorter than 1% of that
/// (a piece's ends merged into its neighbours, over and over while any is removed and two or more
/// are left; a contour that is one whole circle is left as it is). Where the shape is exactly twice
/// the level wide, the offset has no width and gives nothing. The distance grid's contour runs out
/// along such a ridge and back the same way; those runs are taken out, and a loop thinner than
/// the engine's tolerance (mean half-width, area over perimeter) is dropped. Seen in the person's
/// islands job: two bars 30 mm high joined by a 7 mm neck, the ring at 15 mm in is only the bump
/// at the neck (x 149 to 156), not the whole middle line of each bar.
fn area_contours(field: &Field, level: f64, tolerance: f64, exact: Option<&[Vec<P>]>) -> Vec<Vec<P>> {
    // Shapes all closed: offset them exactly, so the corners
    // where two offsets meet are sharp where the grid would round them off (the person's islands
    // job: a ring meeting the offset of a round island at 7.6 degrees, 0.65 mm along the line short
    // on the grid). The arcs are drawn within the engine's tolerance; points are put a quarter of
    // a tool apart along straight stretches, so a ring can be started near the tool anywhere.
    if let Some(loops) = exact {
        // Further in than any point of the shape, nothing is left; found out from the grid, as
        // offsetting a loop past its own middle tangles it and takes a hundred times as long.
        let deepest = field.d.iter().copied().fold(f32::MIN, f32::max) as f64;
        if level > deepest + 2.0 * field.cell {
            return Vec::new();
        }
        let engine = tolerance * OFFSET_TOLERANCE_SHARE;
        let arc_step = (8.0 * engine / level.max(field.cell)).sqrt().clamp(0.02, 0.5);
        return crate::solid::shrunk(loops, level, arc_step)
            .into_iter()
            .map(|r| densify_loop(&r, field.cell * EXACT_RING_SPACING_CELLS))
            .collect();
    }
    let engine = tolerance * OFFSET_TOLERANCE_SHARE;
    let tidy = engine * TIDY_SHARE;
    let tol = field.cell * BACK_TRACK_SHARE;
    let thinnest = tol.max(engine);
    field
        .contours(level)
        .into_iter()
        .map(|l| without_short_pieces(without_back_tracks(l, tol), tidy))
        .filter(|l| {
            let n = l.len();
            let perimeter: f64 = (0..n).map(|k| (l[(k + 1) % n][0] - l[k][0]).hypot(l[(k + 1) % n][1] - l[k][1])).sum();
            n >= 3 && signed_area(l).abs() > thinnest * perimeter
        })
        .collect()
}

/// The spacing of points along an exactly offset ring's straight stretches, in grid cells: 16, a
/// quarter of the tool (the grid is 1/64 of it). Closer gives the same cuts with more points;
/// none leaves a ring's start only at its corners, and rings stop linking.
const EXACT_RING_SPACING_CELLS: f64 = 16.0;

/// A closed loop without the points that lie on the straight line through their neighbours
/// (within a millionth of a millimetre), its first point kept.
fn without_straight_points(pts: Vec<P>) -> Vec<P> {
    let n = pts.len();
    if n < 4 {
        return pts;
    }
    let on_line = |a: P, p: P, b: P| {
        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        len > 0.0
            && ((p[0] - a[0]) * (b[1] - a[1]) - (p[1] - a[1]) * (b[0] - a[0])).abs() / len < crate::geom::NEAR
            && (p[0] - a[0]) * (b[0] - p[0]) + (p[1] - a[1]) * (b[1] - p[1]) >= 0.0
    };
    let mut out = vec![pts[0]];
    for k in 1..n {
        // `out` starts with the first point, so it is never empty.
        if !on_line(*out.last().unwrap(), pts[k], pts[(k + 1) % n]) {
            out.push(pts[k]);
        }
    }
    out
}

/// A closed loop with points put in along its pieces, no further apart than `step`.
fn densify_loop(l: &[P], step: f64) -> Vec<P> {
    let n = l.len();
    let mut out = Vec::new();
    for k in 0..n {
        let (a, b) = (l[k], l[(k + 1) % n]);
        let m = (((b[0] - a[0]).hypot(b[1] - a[1]) / step).ceil() as usize).max(1);
        for i in 0..m {
            let t = i as f64 / m as f64;
            out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }
    out
}

/// A ring with an ear at each of its sharp corners: out along the middle line's branch into the
/// corner, away from the ring's inside, until the distance from the walls has dropped by `drop`,
/// and back. The branch is followed through the sharp corners of `between`, the exact offsets at
/// levels going down to the end of the ear, each the nearest to the point before; with none near,
/// the ear goes straight along the corner's bisector. The ring has the region on its left (outer
/// loops anticlockwise, holes clockwise), so a corner the region turns round is a left turn.
/// Corners turning less than `EAR_CORNER_DEGREES` are an offset arc's pieces and get none.
fn with_corner_ears(
    ring: Vec<P>,
    drop: f64,
    between: &[Vec<Vec<P>>],
    pieces: &mut Vec<(Vec<P>, Vec<P>)>,
    reach_piece: f64,
    cell: f64,
) -> Vec<P> {
    let n = ring.len();
    if drop <= 0.0 || n < 3 {
        return ring;
    }
    let sharp = |a: P, p: P, b: P| -> Option<([f64; 2], [f64; 2], f64)> {
        let (la, lb) = ((p[0] - a[0]).hypot(p[1] - a[1]), (b[0] - p[0]).hypot(b[1] - p[1]));
        if la < crate::geom::SAME || lb < crate::geom::SAME {
            return None;
        }
        let (u, v) = ([(p[0] - a[0]) / la, (p[1] - a[1]) / la], [(b[0] - p[0]) / lb, (b[1] - p[1]) / lb]);
        let turn = (u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1]);
        (turn >= EAR_CORNER_DEGREES.to_radians()).then_some((u, v, turn))
    };
    let mut out = Vec::with_capacity(n + 16);
    for k in 0..n {
        let (a, p, b) = (ring[(k + n - 1) % n], ring[k], ring[(k + 1) % n]);
        out.push(p);
        let Some((u, v, turn)) = sharp(a, p, b) else { continue };

        let half = (std::f64::consts::PI - turn) / 2.0;
        let (bx, by) = (u[0] - v[0], u[1] - v[1]);
        let bl = bx.hypot(by);
        if bl < crate::geom::SAME || half.sin() < crate::geom::NEAR {
            continue;
        }
        let reach = drop / half.sin();
        let straight = [p[0] + bx / bl * reach, p[1] + by / bl * reach];
        // Only at a real corner: a ring's way still turning by that much a tool's diameter before
        // and after. A step in a ragged side (a thin ring along a font's outline in the person's
        // logo in a saved job) goes on straight either side of it.
        let along = |from: usize, back: bool, length: f64| {
            let (mut gone, mut k) = (0.0, from);
            loop {
                let next = if back { (k + n - 1) % n } else { (k + 1) % n };
                gone += (ring[next][0] - ring[k][0]).hypot(ring[next][1] - ring[k][1]);
                k = next;
                if gone >= length || k == from {
                    return ring[k];
                }
            }
        };
        let span = 2.0 * (reach_piece - cell);
        let (before, after) = (along(k, true, span), along(k, false, span));
        let (wu, wv) = ([p[0] - before[0], p[1] - before[1]], [after[0] - p[0], after[1] - p[1]]);
        let wide = (wu[0] * wv[1] - wu[1] * wv[0]).atan2(wu[0] * wv[0] + wu[1] * wv[1]);
        if wide < EAR_CORNER_DEGREES.to_radians() {
            continue;
        }
        // Along the branch: each level's sharp corner nearest the point before, no further than
        // the straight way's step would take it, twice over.
        let mut way: Vec<P> = Vec::new();
        let mut at = p;
        let each = reach / between.len().max(1) as f64;
        for level in between {
            let found = level
                .iter()
                .flat_map(|l| {
                    let m = l.len();
                    (0..m).filter(move |&j| sharp(l[(j + m - 1) % m], l[j], l[(j + 1) % m]).is_some()).map(move |j| l[j])
                })
                .map(|q| ((q[0] - at[0]).hypot(q[1] - at[1]), q))
                .filter(|(d, _)| *d <= 2.0 * each)
                .min_by(|x, y| x.0.total_cmp(&y.0));
            match found {
                Some((_, q)) => {
                    way.push(q);
                    at = q;
                }
                None => {
                    way.clear();
                    break;
                }
            }
        }
        if way.len() != between.len() || between.is_empty() {
            // The branch bends too much to follow level by level: the leftover piece at this
            // corner, if there is one, is the ear, all along its middle (a corner meeting an arc
            // in the person's saved jobs: the saved ear runs 5 mm round the curve).
            let found = pieces
                .iter()
                .enumerate()
                .filter_map(|(k, (_, m))| {
                    m.iter().enumerate().map(|(j, q)| ((q[0] - p[0]).hypot(q[1] - p[1]), k, j)).min_by(|a, b| a.0.total_cmp(&b.0))
                })
                .filter(|(d, _, _)| *d <= reach_piece)
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, k, _)) = found {
                let (_, middle) = pieces.swap_remove(k);
                // Not the piece's corners on the edge of what this ring clears: those are spurs
                // off its middle, within the ring's reach already.
                let reached = |q: &P| (0..n).any(|t| crate::geom::dist2_seg(*q, ring[t], ring[(t + 1) % n]) <= reach_piece * reach_piece);
                let middle: Vec<P> = middle.into_iter().filter(|q| !reached(q)).collect();
                let m = middle.len();
                if let Some(j) = (0..m).min_by(|a, b| {
                    (middle[*a][0] - p[0]).hypot(middle[*a][1] - p[1]).total_cmp(&(middle[*b][0] - p[0]).hypot(middle[*b][1] - p[1]))
                }) {
                    out.extend((0..=m).map(|t| middle[(j + t) % m]));
                    out.push(p);
                    continue;
                }
            }
            way = vec![straight];
        }
        out.extend(way.iter().copied());
        out.extend(way.iter().rev().skip(1).copied());
        out.push(p);
    }
    out
}

/// How many levels the branch into a corner is followed through for an ear.
const EAR_LEVELS: usize = 4;

/// The least a ring turns at a corner for it to get an ear (degrees): offset arcs turn by under
/// 30 degrees a piece.
const EAR_CORNER_DEGREES: f64 = 35.0;

/// What lies past the reach of a ring at `level` (its level and the tool's `radius` in) and out
/// of reach of the next, at `next_level` (its region grown by the radius): each piece's outline
/// and its middle line, out and back. Slivers thinner than a grid cell are left out.
fn leftover_pieces(field: &Field, loops: &[Vec<P>], level: f64, next_level: f64, radius: f64, tolerance: f64) -> Vec<(Vec<P>, Vec<P>)> {
    let engine = tolerance * OFFSET_TOLERANCE_SHARE;
    let arc = |l: f64| (8.0 * engine / l.max(field.cell)).sqrt().clamp(0.02, 0.5);
    let beyond = crate::solid::shrunk(loops, level + radius, arc(level + radius));
    let inner = crate::solid::shrunk(loops, next_level, arc(next_level));
    if beyond.is_empty() {
        return Vec::new();
    }
    let reached = if inner.is_empty() { Vec::new() } else { crate::solid::shrunk(&inner, -radius, arc(radius)) };
    let pieces = crate::solid::overlay(&beyond, &reached, i_overlay::core::overlay_rule::OverlayRule::Difference);
    let mut out = Vec::new();
    for piece in pieces {
        let Some(outline) = piece.first() else { continue };
        let n = outline.len();
        let perimeter: f64 = (0..n).map(|k| (outline[(k + 1) % n][0] - outline[k][0]).hypot(outline[(k + 1) % n][1] - outline[k][1])).sum();
        if n < 3 || signed_area(outline).abs() <= field.cell * perimeter {
            continue;
        }
        // Climbing the field can leave a small piece on its high side: what is outside the piece
        // (by more than a grid cell) is not its middle.
        let around = [Path::closed(outline.clone())];
        let inside = |q: &P| {
            inside_even_odd(around.iter(), *q)
                || (0..n).any(|k| crate::geom::dist2_seg(*q, outline[k], outline[(k + 1) % n]) <= field.cell * field.cell)
        };
        let middle: Vec<P> = middle_line_of(field, outline, true).into_iter().filter(inside).collect();
        if middle.len() < 2 {
            continue;
        }
        out.push((outline.clone(), without_repeats(crate::geom::simplify_loop(&middle, field.cell * STROKE_THIN_CELLS), field.cell)));
    }
    out
}

/// Of the leftover pieces, the middles of those the next ring's path, with its ears, comes within
/// the tool's radius of somewhere but not all round.
fn leftover_strokes(field: &Field, pieces: &[(Vec<P>, Vec<P>)], radius: f64, next: &[Vec<P>], whole: &[Vec<P>]) -> Vec<Vec<P>> {
    let segments: Vec<(P, P)> = next.iter().flat_map(|r| (0..r.len()).map(move |k| (r[k], r[(k + 1) % r.len()]))).collect();
    let near_next = |q: P| segments.iter().any(|(a, b)| crate::geom::dist2_seg(q, *a, *b) <= (radius * 1.02 + field.cell).powi(2));
    // A whole loop the stroke along the middle before already cuts is the same piece again: the
    // same size, round the same place.
    let bounds = |l: &[P]| {
        l.iter()
            .fold(([f64::MAX; 2], [f64::MIN; 2]), |(lo, hi), q| ([lo[0].min(q[0]), lo[1].min(q[1])], [hi[0].max(q[0]), hi[1].max(q[1])]))
    };
    let same = |a: &[P], b: &[P]| {
        let ((la, ha), (lb, hb)) = (bounds(a), bounds(b));
        (0..2).all(|k| (la[k] - lb[k]).abs() <= field.cell * 2.0 && (ha[k] - hb[k]).abs() <= field.cell * 2.0)
    };
    pieces
        .iter()
        .filter(|(outline, _)| !outline.iter().all(|q| near_next(*q)) && !whole.iter().any(|w| same(w, outline)))
        .map(|(_, middle)| middle.clone())
        .collect()
}

/// A stroke with the trips it makes twice taken out: out to a point and back, then out to the
/// same point and back again (the loop's two sides of a corner both land on the branch into it),
/// is one trip. Points within `same` count as one place.
fn without_repeats(pts: Vec<P>, same: f64) -> Vec<P> {
    let near = |a: P, b: P| (a[0] - b[0]).hypot(a[1] - b[1]) <= same;
    let mut out: Vec<P> = Vec::with_capacity(pts.len());
    for p in pts {
        // Here again where the tool was two points ago, having just gone out and back: the trip
        // out and back is done again from here, so the last two points go.
        let n = out.len();
        if n >= 3 && near(p, out[n - 2]) && near(out[n - 1], out[n - 3]) {
            out.truncate(n - 1);
            continue;
        }
        if out.last().is_none_or(|q| !near(*q, p)) {
            out.push(p);
        }
    }
    out
}

/// How far a pocket's stroke along the middle may wander from a straight line and still be
/// drawn as one, in grid cells (the grid puts it a few hundredths of a millimetre either way).
const STROKE_THIN_CELLS: f64 = 0.3;

/// The offset engine's tolerance as a share of the toolpath's.
const OFFSET_TOLERANCE_SHARE: f64 = 0.5;
/// Pieces shorter than this share of the engine's tolerance are tidied away before offsetting.
const TIDY_SHARE: f64 = 0.01;

/// A closed loop with its pieces shorter than `shortest` taken out, as a contour is
/// tidied: each such piece's ends are merged, again and again while any goes and at least three
/// points are left.
fn without_short_pieces(mut l: Vec<P>, shortest: f64) -> Vec<P> {
    loop {
        let n = l.len();
        if n <= 3 {
            return l;
        }
        let Some(k) = (0..n).find(|&k| (l[(k + 1) % n][0] - l[k][0]).hypot(l[(k + 1) % n][1] - l[k][1]) < shortest) else { return l };
        l.remove((k + 1) % n);
    }
}

/// How far off a line a contour may wander and still be going back along it, as a share of the
/// grid's cell.
const BACK_TRACK_SHARE: f64 = 0.05;

/// A closed loop with the stretches where it goes out and comes straight back taken out: a point
/// where the way turns right round (within `tol`) goes, again and again, all the way round.
fn without_back_tracks(l: Vec<P>, tol: f64) -> Vec<P> {
    let back = |a: P, p: P, b: P| {
        let (u, v) = ([p[0] - a[0], p[1] - a[1]], [b[0] - p[0], b[1] - p[1]]);
        let (lu, lv) = (u[0].hypot(u[1]), v[0].hypot(v[1]));
        if lu < crate::geom::NIL || lv < crate::geom::NIL {
            return true;
        }
        (u[0] * v[1] - u[1] * v[0]).abs() <= tol * lu.max(lv) && u[0] * v[0] + u[1] * v[1] < 0.0
    };
    let pass = |pts: Vec<P>| -> Vec<P> {
        let mut out: Vec<P> = Vec::with_capacity(pts.len());
        for p in pts {
            while out.len() >= 2 && back(out[out.len() - 2], out[out.len() - 1], p) {
                out.pop();
            }
            if out.last().is_none_or(|q| (q[0] - p[0]).hypot(q[1] - p[1]) > crate::geom::NIL) {
                out.push(p);
            }
        }
        out
    };
    // Twice, the second time from halfway round, so a run across the loop's start goes too.
    let mut once = pass(l);
    let half = once.len() / 2;
    once.rotate_left(half);
    let mut out = pass(once);
    // The joint where it closes.
    while out.len() >= 3 && back(out[out.len() - 1], out[0], out[1]) {
        out.remove(0);
    }
    while out.len() >= 3 && back(out[out.len() - 2], out[out.len() - 1], out[0]) {
        out.pop();
    }
    out
}

/// The circle a closed loop runs round, if it is one: a dozen points or more, all on it within a
/// thousandth of its radius.
fn round_loop(pts: &[P]) -> Option<(P, f64)> {
    let n = pts.len();
    if n < 12 {
        return None;
    }
    let (a, b, c) = (pts[0], pts[n / 3], pts[2 * n / 3]);
    let (bx, by, cx, cy) = (b[0] - a[0], b[1] - a[1], c[0] - a[0], c[1] - a[1]);
    let d = 2.0 * (bx * cy - by * cx);
    if d.abs() < crate::geom::NIL {
        return None;
    }
    let (b2, c2) = (bx * bx + by * by, cx * cx + cy * cy);
    let centre = [a[0] + (cy * b2 - by * c2) / d, a[1] + (bx * c2 - cx * b2) / d];
    let r = (a[0] - centre[0]).hypot(a[1] - centre[1]);
    let tol = (r * 1e-3).max(crate::geom::NEAR);
    pts.iter().all(|p| ((p[0] - centre[0]).hypot(p[1] - centre[1]) - r).abs() <= tol).then_some((centre, r))
}

/// Starts a closed loop at its point nearest to `target`, adding one there if need be.
fn start_loop_near_point(pts: &mut Vec<P>, target: P) {
    let n = pts.len();
    let mut best = (f64::MAX, 0, target);
    for i in 0..n {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let t = (((target[0] - a[0]) * dx + (target[1] - a[1]) * dy) / (dx * dx + dy * dy).max(1e-18)).clamp(0.0, 1.0);
        let q = [a[0] + dx * t, a[1] + dy * t];
        let d = (q[0] - target[0]).hypot(q[1] - target[1]);
        if d < best.0 {
            best = (d, i, q);
        }
    }
    pts.rotate_left((best.1 + 1) % n);
    let first = pts[0];
    let last = pts[n - 1];
    if (first[0] - best.2[0]).hypot(first[1] - best.2[1]) > crate::geom::SAME
        && (last[0] - best.2[0]).hypot(last[1] - best.2[1]) > crate::geom::SAME
    {
        pts.insert(0, best.2);
    } else if (last[0] - best.2[0]).hypot(last[1] - best.2[1]) <= crate::geom::SAME {
        pts.rotate_right(1);
    }
}

/// Starts each worked-out loop level with the start of the shape it came from.
fn start_from_shapes(items: &mut [(Vec<P>, bool)], paths: &[Path], reach: f64) {
    // Each closed shape's start, with the points before and after it.
    let starts: Vec<(P, P, P)> =
        paths.iter().filter(|p| p.closed && p.pts.len() >= 3).map(|p| (p.pts[0], p.pts[p.pts.len() - 1], p.pts[1])).collect();
    for (pts, closed) in items.iter_mut() {
        if !*closed || pts.len() < 2 {
            continue;
        }
        let Some((lo, hi)) = bbox([&Path::closed(pts.clone())]) else { continue };
        let line = Path::closed(pts.clone());
        let near = starts
            .iter()
            .filter(|(s, _, _)| s[0] >= lo[0] - reach && s[0] <= hi[0] + reach && s[1] >= lo[1] - reach && s[1] <= hi[1] + reach);
        if let Some((start, before, after)) = near.min_by(|a, b| distance_to_path(a.0, &line).total_cmp(&distance_to_path(b.0, &line))) {
            start_loop_near_point(pts, *start);
            start_at_corner_arc(pts, *start, *before, *after);
        }
    }
}

/// Where a shape starts at a corner, its offset loop goes round that corner on an arc, and
/// every point of the arc is as near the start. The loop starts where the arc
/// begins, in the direction of travel, as the saved jobs show on a keyhole whose start is the
/// corner where the round part meets the neck.
fn start_at_corner_arc(pts: &mut Vec<P>, start: P, before: P, after: P) {
    let unit = |a: P, b: P| {
        let l = (b[0] - a[0]).hypot(b[1] - a[1]);
        (l > crate::geom::SAME).then(|| [(b[0] - a[0]) / l, (b[1] - a[1]) / l])
    };
    let (Some(din), Some(dout)) = (unit(before, start), unit(start, after)) else { return };
    let turn = (din[0] * dout[1] - din[1] * dout[0]).atan2(din[0] * dout[0] + din[1] * dout[1]);
    if turn.abs() < 5f64.to_radians() || pts.len() < 3 {
        return;
    }
    let d = (pts[0][0] - start[0]).hypot(pts[0][1] - start[1]);
    if d < crate::geom::NEAR {
        return;
    }
    let line = Path::closed(pts.clone());
    // The ends of the arc: square off each side of the corner, on the side the loop is.
    let end_of = |dir: P| {
        let a = [start[0] - dir[1] * d, start[1] + dir[0] * d];
        let b = [start[0] + dir[1] * d, start[1] - dir[0] * d];
        if distance_to_path(a, &line) <= distance_to_path(b, &line) {
            a
        } else {
            b
        }
    };
    let (e1, e2) = (end_of(din), end_of(dout));
    let arc = d * turn.abs();
    if (e1[0] - e2[0]).hypot(e1[1] - e2[1]) < crate::geom::NEAR
        || distance_to_path(e1, &line) > d * 0.05 + 1e-3
        || distance_to_path(e2, &line) > d * 0.05 + 1e-3
    {
        return;
    }
    // Along the loop from its start to the point nearest `q`.
    let along_to = |pts: &[P], q: P| {
        let n = pts.len();
        let (mut run, mut best) = (0.0, (f64::MAX, 0.0));
        for i in 0..n {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let len = dx.hypot(dy);
            let t = (((q[0] - a[0]) * dx + (q[1] - a[1]) * dy) / (len * len).max(1e-18)).clamp(0.0, 1.0);
            let off = (a[0] + dx * t - q[0]).hypot(a[1] + dy * t - q[1]);
            if off < best.0 {
                best = (off, run + len * t);
            }
            run += len;
        }
        best.1
    };
    // Both ends are as near the start: on two copies of one shape (the 80 cm plates' accessory
    // holes, 200 mm apart) a saved job starts one at each end, so the choice can't be told.
    for (first, second) in [(e1, e2), (e2, e1)] {
        let mut trial = pts.clone();
        start_loop_near_point(&mut trial, first);
        if along_to(&trial, second) <= arc * 1.5 + d * 0.05 {
            *pts = trial;
            return;
        }
    }
}

/// A point on the box around a shape, counted round from the top left.
fn spot_on_box(pts: &[P], place: u8) -> Option<P> {
    let (lo, hi) = bbox([&Path::closed(pts.to_vec())])?;
    let (mx, my) = ((lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0);
    Some(
        [[lo[0], hi[1]], [mx, hi[1]], [hi[0], hi[1]], [hi[0], my], [hi[0], lo[1]], [mx, lo[1]], [lo[0], lo[1]], [lo[0], my]]
            [place.min(7) as usize],
    )
}

/// An open line starts from whichever end is nearer the chosen point.
fn start_line_at(pts: &mut [P], place: u8) {
    let Some(target) = spot_on_box(pts, place) else { return };
    let far = |p: P| (p[0] - target[0]).hypot(p[1] - target[1]);
    if far(pts[pts.len() - 1]) < far(pts[0]) {
        pts.reverse();
    }
}

fn distance_to_path(q: P, path: &Path) -> f64 {
    let n = path.pts.len();
    let spans = if path.closed { n } else { n.saturating_sub(1) };
    let mut best = path.pts.first().map_or(f64::MAX, |p| (p[0] - q[0]).hypot(p[1] - q[1]));
    for i in 0..spans {
        let (a, b) = (path.pts[i], path.pts[(i + 1) % n]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let t = (((q[0] - a[0]) * dx + (q[1] - a[1]) * dy) / (dx * dx + dy * dy).max(1e-18)).clamp(0.0, 1.0);
        best = best.min((a[0] + dx * t - q[0]).hypot(a[1] + dy * t - q[1]));
    }
    best
}

/// The tolerance a toolpath works to: the default,
/// the same for 2D, 3D and V-Carve toolpaths, 0.0003937 inch, which is 0.01 mm (kept within
/// 0.00004 and 0.02 inch when read back). The saved
/// test job has it (0.010 mm).
const DEFAULT_TOLERANCE_INCH: f64 = 0.00039370078740000005;

fn toolpath_tolerance(op: &Op) -> f64 {
    if op.tool.metric {
        DEFAULT_TOLERANCE_INCH * 25.4
    } else {
        DEFAULT_TOLERANCE_INCH
    }
}

/// The size of the circle cut where a place is only just as wide as the tool, as a share of the
/// tool's radius (estimated from one saved job: 0.015 mm with a 3 mm tool).
const SNUG_CIRCLE_SHARE: f64 = 0.01;

/// The widest point of each part of the shape that is no wider than the tool but within
/// `tolerance` of it: there the first ring, a radius in, comes to nothing, yet the tool fits. The
/// grid's best point is refined on the shapes themselves.
fn snug_spots(field: &Field, paths: &[Path], radius: f64, tolerance: f64) -> Vec<P> {
    let (nx, ny, cell) = (field.nx, field.ny, field.cell);
    let exact = |q: P| -> f64 {
        if field.sample(q[0], q[1]) <= 0.0 {
            return -1.0;
        }
        paths.iter().filter(|p| p.closed).map(|p| distance_to_path(q, p)).fold(f64::MAX, f64::min)
    };
    let mut seen = vec![false; nx * ny];
    let mut out = Vec::new();
    for start in 0..nx * ny {
        if seen[start] || field.d[start] <= 0.0 {
            continue;
        }
        let (mut best, mut widest) = (start, field.d[start]);
        let mut todo = vec![start];
        seen[start] = true;
        while let Some(i) = todo.pop() {
            if field.d[i] > widest {
                (best, widest) = (i, field.d[i]);
            }
            let (ix, iy) = (i % nx, i / nx);
            let around = [(ix + 1 < nx).then(|| i + 1), (ix > 0).then(|| i - 1), (iy + 1 < ny).then(|| i + nx), (iy > 0).then(|| i - nx)];
            for j in around.into_iter().flatten() {
                if !seen[j] && field.d[j] > 0.0 {
                    seen[j] = true;
                    todo.push(j);
                }
            }
        }
        let widest = widest as f64;
        if widest >= radius || widest < radius - tolerance - 2.0 * cell {
            continue;
        }
        // Climb to the true widest point from the grid's.
        let mut p = [field.x0 + (best % nx) as f64 * cell, field.y0 + (best / nx) as f64 * cell];
        let mut d = exact(p);
        let mut stride = cell;
        while stride > cell * 1e-4 {
            let moved = (0..8)
                .map(|k| {
                    let a = std::f64::consts::TAU * k as f64 / 8.0;
                    let q = [p[0] + stride * a.cos(), p[1] + stride * a.sin()];
                    (q, exact(q))
                })
                .filter(|(_, dq)| *dq > d)
                .max_by(|a, b| a.1.total_cmp(&b.1));
            match moved {
                Some((q, dq)) => (p, d) = (q, dq),
                None => stride *= 0.5,
            }
        }
        if d < radius && d > radius - tolerance {
            out.push(p);
        }
    }
    out
}

/// Whether a tool of radius `radius` following a loop stays off every shape.
fn stays_clear(route: &[P], paths: &[Path], radius: f64) -> bool {
    let n = route.len();
    (0..n).all(|i| {
        let (a, b) = (route[i], route[(i + 1) % n]);
        let steps = (((b[0] - a[0]).hypot(b[1] - a[1]) / (radius / 4.0).max(crate::geom::NEAR)).ceil() as usize).clamp(1, 200);
        (0..steps).all(|k| {
            let t = k as f64 / steps as f64;
            let q = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            paths.iter().all(|p| distance_to_path(q, p) >= radius * 0.999) && !inside_even_odd(paths, q)
        })
    })
}

/// An outline `d` outside a closed shape whose corners stay square, not rounded by the tool.
fn sharp_offset(path: &Path, d: f64) -> Vec<P> {
    let mut pts = path.pts.clone();
    if signed_area(&pts) < 0.0 {
        pts.reverse();
    }
    let n = pts.len();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let (a, p, b) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
        let (la, lb) = ((p[0] - a[0]).hypot(p[1] - a[1]).max(crate::geom::NIL), (b[0] - p[0]).hypot(b[1] - p[1]).max(crate::geom::NIL));
        // Outward is to the right when going anticlockwise.
        let (n1, n2) = ([(p[1] - a[1]) / la, -(p[0] - a[0]) / la], [(b[1] - p[1]) / lb, -(b[0] - p[0]) / lb]);
        let (mx, my) = (n1[0] + n2[0], n1[1] + n2[1]);
        let len = mx.hypot(my).max(crate::geom::NIL);
        let cos_half = (len / 2.0).max(1e-3);
        // A very sharp point would run far off: past that it is cut across.
        if 1.0 / cos_half > 4.0 {
            out.push([p[0] + n1[0] * d, p[1] + n1[1] * d]);
            out.push([p[0] + n2[0] * d, p[1] + n2[1] * d]);
        } else {
            let k = d / cos_half / len;
            out.push([p[0] + mx * k, p[1] + my * k]);
        }
    }
    out
}

/// Cuts along a loop at depth `z`, optionally ramping in and leaving tabs.
/// How far along its path the tool stays up to leave a tab of the length asked for: its width takes
/// half of itself out of the material at each end.
fn tab_reach(op: &Op) -> f64 {
    op.tab_length + op.tool.dia
}

fn walk(e: &mut Emit, pts: &[P], closed: bool, z: f64, op: &Op, ramp_from: Option<f64>, tab_z: Option<f64>) {
    walk_from(e, pts, closed, z, op, ramp_from, tab_z, 0.0, true);
}

/// Cuts along a loop as `walk` does, its tabs where they stand on the loop started `shift` further
/// back, and with `recut` false leaving out the cut at depth along a ramp's stretch.
#[allow(clippy::too_many_arguments)]
fn walk_from(e: &mut Emit, pts: &[P], closed: bool, z: f64, op: &Op, ramp_from: Option<f64>, tab_z: Option<f64>, shift: f64, recut: bool) {
    let ramp_length = ramp_from.map_or(0.0, |from| ramp_distance(op, from, z));
    if pts.len() < 2 {
        return;
    }
    let mut route: Vec<P> = pts.to_vec();
    if closed {
        route.push(pts[0]);
    }
    let mut stations = vec![0.0];
    for w in route.windows(2) {
        stations.push(stations.last().copied().unwrap_or(0.0) + ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2)).sqrt());
    }
    let total = stations.last().copied().unwrap_or(0.0);
    if total <= 0.0 {
        return;
    }
    let tabs: Vec<(f64, f64)> = match tab_z {
        Some(_) if tabs_wanted(op) => tab_spans(pts, total, op, shift),
        _ => Vec::new(),
    };
    let ramp_len = ramp_length.min(total);
    let height = |s: f64, after_tab_edge: bool| -> f64 {
        let mut h = z;
        if let Some(from) = ramp_from {
            if s < ramp_len {
                h = from + (z - from) * s / ramp_len.max(crate::geom::SAME);
            }
        }
        if let Some(top) = tab_z {
            let eps = if after_tab_edge { 1e-9 } else { -1e-9 };
            if tabs.iter().any(|(a, b)| s + eps > *a && s + eps < *b) {
                h = h.max(top);
            }
        }
        h
    };
    let mut breaks: Vec<f64> = stations.clone();
    for (a, b) in &tabs {
        breaks.extend([*a, *b].into_iter().filter(|s| *s > 0.0 && *s < total));
    }
    if ramp_len > 0.0 {
        breaks.push(ramp_len);
    }
    breaks.sort_by(f64::total_cmp);
    breaks.dedup_by(|a, b| (*a - *b).abs() < crate::geom::SAME);
    let position = |s: f64| -> P {
        let i = stations.partition_point(|v| *v < s).clamp(1, route.len() - 1);
        let (a, b) = (route[i - 1], route[i]);
        let span = (stations[i] - stations[i - 1]).max(crate::geom::NIL);
        let t = ((s - stations[i - 1]) / span).clamp(0.0, 1.0);
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
    };
    // When following a model, keep steps short enough to trace its surface.
    let step = e.project.map(|g| g.cell);
    let mut prev: Option<f64> = None;
    for s in breaks.iter().copied() {
        let p = position(s);
        if let (Some(cell), Some(prev)) = (step, prev) {
            let n = ((s - prev) / cell).floor() as usize;
            for k in 1..=n {
                let si = prev + (s - prev) * k as f64 / (n + 1) as f64;
                let q = position(si);
                e.feed(q[0], q[1], height(si, true));
            }
        }
        let (before, after) = (height(s, false), height(s, true));
        if prev.is_some() {
            e.feed(p[0], p[1], before);
        }
        if prev.is_none() || (after - before).abs() > crate::geom::NIL {
            e.feed(p[0], p[1], after);
        }
        prev = Some(s);
    }
    // A ramp on a closed loop leaves its first stretch shallow, so cut it again at depth, tabs left standing.
    if recut && closed && ramp_len > 0.0 {
        let flat = |s: f64, after_tab_edge: bool| -> f64 {
            let eps = if after_tab_edge { 1e-9 } else { -1e-9 };
            match tab_z {
                Some(top) if tabs.iter().any(|(a, b)| s + eps > *a && s + eps < *b) => z.max(top),
                _ => z,
            }
        };
        for s in breaks.into_iter().filter(|s| *s > 0.0 && *s <= ramp_len + crate::geom::NIL) {
            let p = position(s);
            let (before, after) = (flat(s, false), flat(s, true));
            e.feed(p[0], p[1], before);
            if (after - before).abs() > crate::geom::NIL {
                e.feed(p[0], p[1], after);
            }
        }
    }
}

fn oriented(mut pts: Vec<P>, ccw: bool) -> Vec<P> {
    if (signed_area(&pts) > 0.0) != ccw {
        pts.reverse();
    }
    pts
}

/// Where a shape's cut ends: back at its start if it is closed.
fn end_of(item: &(Vec<P>, bool)) -> P {
    if item.1 {
        item.0[0]
    } else {
        item.0[item.0.len() - 1]
    }
}

/// A short way round: always on to the nearest, then undoing wherever the way crosses itself.
fn shortest_way(items: Vec<(Vec<P>, bool)>, from: P) -> Vec<(Vec<P>, bool)> {
    let ends: Vec<(P, P)> = items.iter().map(|item| (item.0[0], end_of(item))).collect();
    let order = shortest_order(&ends, from);
    let mut slots: Vec<Option<(Vec<P>, bool)>> = items.into_iter().map(Some).collect();
    order.into_iter().filter_map(|i| slots[i].take()).collect()
}

/// The order for `shortest_way`, given where each shape starts and ends.
fn shortest_order(ends: &[(P, P)], from: P) -> Vec<usize> {
    let gap = |a: P, b: P| (a[0] - b[0]).hypot(a[1] - b[1]);
    let mut left: Vec<usize> = (0..ends.len()).collect();
    let mut out: Vec<usize> = Vec::with_capacity(ends.len());
    let mut at = from;
    while !left.is_empty() {
        let i = (0..left.len()).min_by(|a, b| gap(ends[left[*a]].0, at).total_cmp(&gap(ends[left[*b]].0, at))).unwrap_or(0);
        let item = left.swap_remove(i);
        at = ends[item].1;
        out.push(item);
    }
    // Turning a stretch round is only as simple as this if each shape ends where it starts.
    let same_ends = ends.iter().all(|e| e.0 == e.1);
    if !same_ends || out.len() < 3 || out.len() > MOST_SHAPES_TO_UNCROSS {
        return out;
    }
    let spot = |list: &[usize], k: usize| ends[list[k]].0;
    for _ in 0..12 {
        let mut better = false;
        for i in 0..out.len() - 1 {
            let before = if i == 0 { from } else { spot(&out, i - 1) };
            for j in i + 1..out.len() {
                let (first, last) = (spot(&out, i), spot(&out, j));
                let now = gap(before, first) + if j + 1 < out.len() { gap(last, spot(&out, j + 1)) } else { 0.0 };
                let then = gap(before, last) + if j + 1 < out.len() { gap(first, spot(&out, j + 1)) } else { 0.0 };
                if then < now - crate::geom::SAME {
                    out[i..=j].reverse();
                    better = true;
                }
            }
        }
        if !better {
            break;
        }
    }
    out
}

/// Past this many, working out a better way would take longer than it is worth.
const MOST_SHAPES_TO_UNCROSS: usize = 3000;

/// How many of the nearest spots each one tries joining up with.
const TOUR_NEIGHBOURS: usize = 8;
/// The most any stretch moves when the way round is shaken up.
const TOUR_SHAKE: usize = 50;

/// Turns the stretch between two places in a loop round, or the rest of the loop if that's shorter.
fn turn_round(order: &mut [usize], place: &mut [usize], from: usize, to: usize) {
    let m = order.len();
    let inside = (to + m - from) % m + 1;
    let (mut a, mut b, swaps) = if inside * 2 <= m { (from, to, inside / 2) } else { ((to + 1) % m, (from + m - 1) % m, (m - inside) / 2) };
    for _ in 0..swaps {
        order.swap(a, b);
        place[order[a]] = a;
        place[order[b]] = b;
        a = (a + 1) % m;
        b = (b + m - 1) % m;
    }
}

/// Undoes crossings in a loop for as long as that shortens it, and says by how much it did.
fn uncross(
    order: &mut [usize],
    place: &mut [usize],
    near: &[Vec<usize>],
    gap: &dyn Fn(usize, usize) -> f64,
    mut waiting: Vec<usize>,
) -> f64 {
    let m = order.len();
    let mut saved = 0.0;
    while let Some(a) = waiting.pop() {
        'tries: for ahead in [true, false] {
            let step = |at: usize| if ahead { (at + 1) % m } else { (at + m - 1) % m };
            let b = order[step(place[a])];
            let ab = gap(a, b);
            for c in near[a].iter().copied() {
                let ac = gap(a, c);
                if ac >= ab {
                    break;
                }
                let d = order[step(place[c])];
                if c == b || d == a {
                    continue;
                }
                let better = ab + gap(c, d) - ac - gap(b, d);
                if better > crate::geom::SAME {
                    if ahead {
                        turn_round(order, place, place[b], place[c]);
                    } else {
                        turn_round(order, place, place[a], place[d]);
                    }
                    saved += better;
                    waiting.extend([a, b, c, d]);
                    break 'tries;
                }
            }
        }
    }
    saved
}

/// The Shortest Path way: a closed loop through the tool's position and every spot, shortened as far
/// as it will go, then started from the tool.
fn shortest_tour(spots: &[P], from: P) -> Vec<usize> {
    let n = spots.len();
    if n < 3 {
        return (0..n).collect();
    }
    let at = |k: usize| if k == 0 { from } else { spots[k - 1] };
    let gap = |a: usize, b: usize| (at(a)[0] - at(b)[0]).hypot(at(a)[1] - at(b)[1]);
    let m = n + 1;
    let mut order: Vec<usize> = Vec::with_capacity(m);
    order.push(0);
    let mut left: Vec<usize> = (1..m).collect();
    while !left.is_empty() {
        let last = order[order.len() - 1];
        let k = (0..left.len()).min_by(|a, b| gap(last, left[*a]).total_cmp(&gap(last, left[*b]))).unwrap_or(0);
        order.push(left.swap_remove(k));
    }
    if n <= MOST_SHAPES_TO_UNCROSS {
        let mut place = vec![0; m];
        for (k, o) in order.iter().enumerate() {
            place[*o] = k;
        }
        let near: Vec<Vec<usize>> = (0..m)
            .map(|a| {
                let mut others: Vec<usize> = (0..m).filter(|o| *o != a).collect();
                let keep = TOUR_NEIGHBOURS.min(others.len());
                if keep < others.len() {
                    others.select_nth_unstable_by(keep, |x, y| gap(a, *x).total_cmp(&gap(a, *y)));
                    others.truncate(keep);
                }
                others.sort_by(|x, y| gap(a, *x).total_cmp(&gap(a, *y)));
                others
            })
            .collect();
        uncross(&mut order, &mut place, &near, &gap, (0..m).collect());
        // Shake up a stretch by swapping two runs of spots, and keep it if that ends up shorter.
        let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut roll = |below: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % below
        };
        if m >= 8 {
            let (mut kept_order, mut kept_place) = (order.clone(), place.clone());
            for _ in 0..m / 10 {
                let most = TOUR_SHAKE.min((m - 2) / 2);
                let (p, one, two) = (roll(m), 1 + roll(most), 1 + roll(most));
                let cell = |k: usize| (p + k) % m;
                let (before, a0, a1, b0, b1, after) = (
                    order[cell(0)],
                    order[cell(1)],
                    order[cell(one)],
                    order[cell(one + 1)],
                    order[cell(one + two)],
                    order[cell(one + two + 1)],
                );
                let added = gap(before, b0) + gap(b1, a0) + gap(a1, after) - gap(before, a0) - gap(a1, b0) - gap(b1, after);
                let first: Vec<usize> = (1..=one).map(|k| order[cell(k)]).collect();
                let second: Vec<usize> = (one + 1..=one + two).map(|k| order[cell(k)]).collect();
                for (k, o) in second.iter().chain(&first).enumerate() {
                    order[cell(k + 1)] = *o;
                    place[*o] = cell(k + 1);
                }
                let saved = uncross(&mut order, &mut place, &near, &gap, vec![before, a0, a1, b0, b1, after]);
                if added - saved < -1e-9 {
                    kept_order.copy_from_slice(&order);
                    kept_place.copy_from_slice(&place);
                } else {
                    order.copy_from_slice(&kept_order);
                    place.copy_from_slice(&kept_place);
                }
            }
        }
    }
    let start = order.iter().position(|o| *o == 0).unwrap_or(0);
    (1..m).map(|k| order[(start + k) % m] - 1).collect()
}

/// What the way of ordering needs to know about a shape.
#[derive(Clone, Copy)]
struct Placed {
    start: P,
    end: P,
    lo: P,
    hi: P,
}

fn placed(item: &(Vec<P>, bool)) -> Placed {
    let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
    for p in &item.0 {
        for k in 0..2 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    Placed { start: item.0[0], end: end_of(item), lo, hi }
}

/// Grid cells are this many times the size of a typical shape.
const CELL_SIZE: f64 = 1.5;
/// Shapes left out at each end when working out that typical size, so odd ones don't count.
const SIZE_TRIM: f64 = 0.1;
const MOST_CELLS: usize = 200;
/// With shapes of no size at all, cells can't be sized from them.
const SMALLEST_SIZE: f64 = 1e-8;
const CELLS_WITHOUT_SIZE: usize = 20;
/// Fewer shapes than this all go in one cell.
const FEWEST_FOR_CELLS: usize = 4;
/// How far the cells reach past the shapes all round.
const CELL_MARGIN: f64 = 0.01;

fn typical_size(mut sizes: Vec<f64>) -> f64 {
    sizes.sort_by(f64::total_cmp);
    let n = sizes.len();
    let (from, to) = (((n as f64 * SIZE_TRIM) as usize), n - (n as f64 * SIZE_TRIM) as usize);
    let kept = &sizes[from..to.max(from + 1).min(n)];
    kept.iter().sum::<f64>() / kept.len().max(1) as f64
}

/// How many columns and rows of cells to sort shapes into.
fn cell_counts(items: &[Placed], level: &[usize], width: f64, height: f64) -> (usize, usize) {
    if level.len() < FEWEST_FOR_CELLS {
        return (1, 1);
    }
    let w = typical_size(level.iter().map(|i| items[*i].hi[0] - items[*i].lo[0]).collect());
    let h = typical_size(level.iter().map(|i| items[*i].hi[1] - items[*i].lo[1]).collect());
    if w < SMALLEST_SIZE || h < SMALLEST_SIZE {
        return (CELLS_WITHOUT_SIZE, CELLS_WITHOUT_SIZE);
    }
    let count = |whole: f64, one: f64| ((whole / (CELL_SIZE * one) + 0.5) as usize).clamp(1, MOST_CELLS);
    (count(width, w), count(height, h))
}

/// The three ways that sweep over cells of shapes.
#[derive(Clone, Copy, PartialEq)]
enum Sweep {
    /// Column by column.
    LeftToRight,
    /// Row by row.
    BottomToTop,
    /// Always on to the nearest cell with something in it.
    Grid,
}

fn swept(items: &[Placed], level: &[usize], sweep: Sweep, from: P) -> Vec<usize> {
    let (mut lo, mut hi) = (from, from);
    for i in level {
        for k in 0..2 {
            lo[k] = lo[k].min(items[*i].lo[k]);
            hi[k] = hi[k].max(items[*i].hi[k]);
        }
    }
    let (width, height) = (hi[0] - lo[0], hi[1] - lo[1]);
    let (nx, ny) = cell_counts(items, level, width, height);
    // The cells in the order they're gone through. Each column or row goes the opposite way to the last.
    let mut route: Vec<usize> = Vec::with_capacity(nx * ny);
    if sweep == Sweep::BottomToTop {
        for row in 0..ny {
            for c in 0..nx {
                route.push(row * nx + if row % 2 == 0 { c } else { nx - 1 - c });
            }
        }
    } else {
        for col in 0..nx {
            for r in 0..ny {
                route.push(if col % 2 == 0 { r } else { ny - 1 - r } * nx + col);
            }
        }
    }
    let mut rank = vec![0; nx * ny];
    for (k, c) in route.iter().enumerate() {
        rank[*c] = k;
    }
    let (x0, y0) = (lo[0] - CELL_MARGIN, lo[1] - CELL_MARGIN);
    let (cw, ch) = ((width + 2.0 * CELL_MARGIN) / nx as f64, (height + 2.0 * CELL_MARGIN) / ny as f64);
    let mut cells: Vec<Vec<usize>> = vec![Vec::new(); nx * ny];
    for i in level {
        let s = items[*i].start;
        let col = (((s[0] - x0) / cw) as usize).min(nx - 1);
        let row = (((s[1] - y0) / ch) as usize).min(ny - 1);
        // On the line between cells it goes in the first of them along the route.
        let mut cell = route[0];
        let mut best = usize::MAX;
        for r in row.saturating_sub(1)..=(row + 1).min(ny - 1) {
            for c in col.saturating_sub(1)..=(col + 1).min(nx - 1) {
                let holds = x0 + c as f64 * cw <= s[0]
                    && s[0] <= x0 + (c + 1) as f64 * cw
                    && y0 + r as f64 * ch <= s[1]
                    && s[1] <= y0 + (r + 1) as f64 * ch;
                if holds && rank[r * nx + c] < best {
                    best = rank[r * nx + c];
                    cell = r * nx + c;
                }
            }
        }
        cells[cell].push(*i);
    }
    let gap = |a: P, b: P| (a[0] - b[0]).hypot(a[1] - b[1]);
    let mut at = from;
    let mut out = Vec::with_capacity(level.len());
    // Within a cell, on to the nearest each time.
    let empty_cell = |cell: &mut Vec<usize>, at: &mut P, out: &mut Vec<usize>| {
        for done in 0..cell.len() {
            let k = (done..cell.len())
                .min_by(|a, b| gap(items[cell[*a]].start, *at).total_cmp(&gap(items[cell[*b]].start, *at)))
                .unwrap_or(done);
            cell.swap(done, k);
            *at = items[cell[done]].end;
            out.push(cell[done]);
        }
        cell.clear();
    };
    if sweep == Sweep::Grid {
        // Always on to the cell with the nearest shape in it, the earlier one if two are as near.
        route.retain(|c| !cells[*c].is_empty());
        while !route.is_empty() {
            let nearest = |cell: &Vec<usize>| cell.iter().map(|i| gap(items[*i].start, at)).fold(f64::MAX, f64::min);
            let k = (0..route.len()).min_by(|a, b| nearest(&cells[route[*a]]).total_cmp(&nearest(&cells[route[*b]]))).unwrap_or(0);
            let next = route.remove(k);
            empty_cell(&mut cells[next], &mut at, &mut out);
        }
    } else {
        for c in route {
            empty_cell(&mut cells[c], &mut at, &mut out);
        }
    }
    out
}

/// Tries the ticked ways of ordering these shapes and keeps the one with the least travel, there and
/// back. With none ticked, left to right, bottom to top and grid are what's tried.
fn order_level(items: &[Placed], level: &[usize], choices: OrderChoices, from: P) -> Vec<usize> {
    let none = !(choices.selection || choices.left_to_right || choices.bottom_to_top || choices.grid || choices.shortest);
    let mut tries: Vec<Vec<usize>> = Vec::new();
    if choices.selection {
        tries.push(level.to_vec());
    }
    if choices.left_to_right || none {
        tries.push(swept(items, level, Sweep::LeftToRight, from));
    }
    if choices.bottom_to_top || none {
        tries.push(swept(items, level, Sweep::BottomToTop, from));
    }
    if choices.grid || none {
        tries.push(swept(items, level, Sweep::Grid, from));
    }
    if choices.shortest {
        let spots: Vec<P> =
            level.iter().map(|i| [(items[*i].start[0] + items[*i].end[0]) / 2.0, (items[*i].start[1] + items[*i].end[1]) / 2.0]).collect();
        tries.push(shortest_tour(&spots, from).into_iter().map(|k| level[k]).collect());
    }
    let cost = |list: &[usize]| {
        let (mut at, mut sum) = (from, 0.0);
        for i in list {
            sum += (items[*i].start[0] - at[0]).hypot(items[*i].start[1] - at[1]);
            at = items[*i].end;
        }
        // The way back to the start counts as well.
        sum + (from[0] - at[0]).hypot(from[1] - at[1])
    };
    let first_leg = |list: &[usize]| list.first().map_or(0.0, |i| (items[*i].start[0] - from[0]).hypot(items[*i].start[1] - from[1]));
    let mut best = tries.remove(0);
    for t in tries {
        let (a, b) = (cost(&t), cost(&best));
        // The first is kept on a tie, but the sums come from points kept as
        // 32-bit floats, so ways that go round the same loop either way tie only within rounding, and
        // which one wins is then down to rounding. Saved jobs show it starting nearest the tool.
        let tied = (a - b).abs() <= TIE_SHARE * b.max(1.0);
        if (!tied && a < b) || (tied && first_leg(&t) < first_leg(&best) - TIE_SHARE * b.max(1.0)) {
            best = t;
        }
    }
    best
}

/// Travels this close, as a share, count as the same.
const TIE_SHARE: f64 = 1e-7;

/// The smallest closed shape around each one is what holds it.
fn holders(all: &[(Vec<P>, bool)], items: &[Placed]) -> Vec<Option<usize>> {
    let area = |i: usize| (items[i].hi[0] - items[i].lo[0]) * (items[i].hi[1] - items[i].lo[1]);
    let closed: Vec<usize> = (0..all.len()).filter(|j| all[*j].1).collect();
    let mut parent: Vec<Option<usize>> = vec![None; all.len()];
    for i in 0..all.len() {
        let s = items[i].start;
        for j in closed.iter().copied().filter(|j| *j != i) {
            let fits = items[j].lo[0] <= s[0] && s[0] <= items[j].hi[0] && items[j].lo[1] <= s[1] && s[1] <= items[j].hi[1];
            if fits
                && area(j) > area(i)
                && parent[i].is_none_or(|p| area(j) < area(p))
                && inside_even_odd(&[Path::closed(all[j].0.clone())], s)
            {
                parent[i] = Some(j);
            }
        }
    }
    parent
}

/// The order to cut shapes in. Each is sequenced among its neighbours, with what lies inside it cut
/// just before it: a part cut free before its holes would shift under the tool.
fn sequence_order(all: &[(Vec<P>, bool)], choices: OrderChoices, from: [f64; 3]) -> Vec<usize> {
    let items: Vec<Placed> = all.iter().map(placed).collect();
    let parent = holders(all, &items);
    let mut held: Vec<Vec<usize>> = vec![Vec::new(); all.len()];
    for (k, p) in parent.iter().enumerate() {
        if let Some(p) = p {
            held[*p].push(k);
        }
    }
    // Each level is ordered from one fixed point, not from wherever the tool will have got to: from
    // the start of the shape around the level above, or from the tool's position at the top.
    fn walk_level(
        level: &[usize],
        items: &[Placed],
        held: &[Vec<usize>],
        choices: OrderChoices,
        from: P,
        owner: Option<usize>,
        out: &mut Vec<usize>,
    ) {
        let next_from = owner.map_or(from, |o| items[o].start);
        for i in order_level(items, level, choices, from) {
            if !held[i].is_empty() {
                walk_level(&held[i], items, held, choices, next_from, Some(i), out);
            }
            out.push(i);
        }
    }
    let top: Vec<usize> = (0..all.len()).filter(|k| parent[*k].is_none()).collect();
    let mut out = Vec::with_capacity(all.len());
    if !top.is_empty() {
        walk_level(&top, &items, &held, choices, [from[0], from[1]], None, &mut out);
    }
    out
}

fn best_order(items: Vec<(Vec<P>, bool)>, choices: OrderChoices, from: [f64; 3]) -> Vec<(Vec<P>, bool)> {
    if items.is_empty() {
        return items;
    }
    let order = sequence_order(&items, choices, from);
    let mut slots: Vec<Option<(Vec<P>, bool)>> = items.into_iter().map(Some).collect();
    order.into_iter().filter_map(|i| slots[i].take()).collect()
}

fn sort_paths(mut items: Vec<(Vec<P>, bool)>, order: Order, from: [f64; 3]) -> Vec<(Vec<P>, bool)> {
    let left = |pts: &[P]| pts.iter().map(|p| p[0]).fold(f64::MAX, f64::min);
    match order {
        Order::AsDrawn => items,
        Order::LeftToRight => {
            items.sort_by(|a, b| left(&a.0).total_cmp(&left(&b.0)));
            items
        }
        Order::Nearest => shortest_way(items, [from[0], from[1]]),
    }
}

fn drill(e: &mut Emit, op: &Op) {
    let mut centres: Vec<(Vec<P>, bool)> = op
        .paths
        .iter()
        .filter_map(|path| bbox([path]))
        .map(|(lo, hi)| (vec![[(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0]], false))
        .collect();
    let from = e.last();
    centres = match op.order_choices {
        Some(choices) => best_order(centres, wanted_order(op, choices), from),
        None => sort_paths(centres, op.order, from),
    };
    for (c, _) in centres {
        let (x, y) = (c[0][0], c[0][1]);
        e.retract();
        let safe = e.m.safe_z;
        e.rapid([x, y, safe]);
        // Down fast to the plunge gap above the material, then drill from there, as the saved jobs
        // do (a fast move to 0.2 or 1 mm above the top before every hole); as `Emit::go_to` does.
        let near = e.z_at(x, y, 0.0) + e.m.plunge_gap;
        let gap = near < safe && near >= e.z_at(x, y, -op.start_depth);
        if gap {
            e.rapid([x, y, near]);
        }
        if op.peck && op.tool.pass_depth > 0.0 {
            let stops = peck_depths(op.start_depth, op.cut_depth, op.tool.pass_depth);
            for (i, z) in stops.iter().enumerate() {
                e.feed(x, y, *z);
                if i + 1 < stops.len() {
                    if op.retract_gap > 0.0 {
                        let lift = if op.retract_to_start { -op.start_depth + op.retract_gap } else { *z + op.retract_gap };
                        e.rapid([x, y, lift]);
                    } else {
                        // Out of the hole altogether, then down fast again.
                        e.rapid([x, y, safe]);
                        if gap {
                            e.rapid([x, y, near]);
                        }
                    }
                }
            }
            e.rapid([x, y, safe]);
        } else {
            e.feed(x, y, -op.cut_depth);
            e.rapid([x, y, safe]);
        }
    }
}

/// Outline and optional fill at one depth, for marking and drag tools.
fn engrave(e: &mut Emit, op: &Op) {
    let z = -op.cut_depth;
    let step = step_of(op);
    let lines: Vec<Path> = op.paths.clone();
    if op.fill {
        if let Some(field) = Field::build(&op.paths, op.tool.dia.max(step), 900) {
            // The field was built, so there are closed shapes and a box round them.
            let (lo, hi) = bbox(&op.paths).unwrap();
            if op.hatch {
                let mut angles = vec![op.raster_angle];
                if op.cross_hatch {
                    angles.push(op.raster_angle + 90.0);
                }
                for a in angles {
                    cut_rows(e, scan_rows(lo, hi, a, step), field.cell, z, &[], &|x, y| field.sample(x, y) >= 0.0, false, None);
                }
            } else {
                let mut level = step;
                loop {
                    let rings = field.contours(level);
                    if rings.is_empty() {
                        break;
                    }
                    for pts in rings {
                        e.go_to(pts[0][0], pts[0][1], z);
                        walk(e, &pts, true, z, op, None, None);
                        e.retract();
                    }
                    level += step;
                }
            }
        }
    }
    for p in lines.iter().filter(|p| p.pts.len() >= 2) {
        e.go_to(p.pts[0][0], p.pts[0][1], z);
        walk(e, &p.pts, p.closed, z, op, None, None);
        e.retract();
    }
}

/// Follows each line with the depth easing in and out along its length.
fn flute(e: &mut Emit, op: &Op) {
    let start_z = -op.start_depth;
    for p in op.paths.iter().filter(|p| p.pts.len() >= 2) {
        let mut pts = p.pts.clone();
        if p.closed {
            pts.push(pts[0]);
        }
        let total: f64 = pts.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum();
        if total <= 0.0 {
            continue;
        }
        let share = (op.flute_ramp / 100.0).clamp(0.01, 1.0);
        let ramp = match op.flute_ends {
            // Two ramps meet in the middle at most.
            FluteEnds::Both => total * share / 2.0,
            _ => total * share,
        };
        let eased = |s: f64| -> f64 {
            let from_start = s / ramp;
            let from_end = (total - s) / ramp;
            match op.flute_ends {
                FluteEnds::Both => from_start.min(from_end).clamp(0.0, 1.0),
                FluteEnds::Start => from_start.clamp(0.0, 1.0),
                FluteEnds::End => from_end.clamp(0.0, 1.0),
            }
        };
        // Short steps, so the slope of the ramp is followed closely.
        let step = (ramp / 24.0).max(total / 2000.0);
        for z in depths(op) {
            let depth_at = |s: f64| start_z + (z - start_z) * eased(s);
            e.go_to(pts[0][0], pts[0][1], depth_at(0.0));
            let mut run = 0.0;
            for w in pts.windows(2) {
                let len = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
                let n = ((len / step).ceil() as usize).max(1);
                for i in 1..=n {
                    let t = i as f64 / n as f64;
                    e.feed(w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t, depth_at(run + len * t));
                }
                run += len;
            }
            e.retract();
        }
    }
}

/// How deep a V-bit goes to cut a chamfer of the chosen width.
pub fn chamfer_depth(op: &Op) -> f64 {
    op.chamfer_width.max(0.0) / (op.tool.angle.to_radians() / 2.0).tan().max(1e-3)
}

/// Runs the tip of a V-bit along each line, deep enough for the chamfer's width.
fn chamfer(e: &mut Emit, op: &Op) {
    let mut deep = op.clone();
    deep.cut_depth = op.start_depth + chamfer_depth(op);
    // Each closed edge the chosen way round: an outer edge as a profile outside it, a hole (inside
    // an odd number of the other edges) as one inside it.
    let lines: Vec<Vec<P>> = op
        .paths
        .iter()
        .enumerate()
        .filter(|(_, p)| p.pts.len() >= 2)
        .map(|(i, p)| {
            if !(op.chamfer_direction && p.closed) {
                return p.pts.clone();
            }
            let around = op
                .paths
                .iter()
                .enumerate()
                .filter(|(j, q)| *j != i && q.closed && inside_even_odd(std::slice::from_ref(*q), p.pts[0]))
                .count();
            let hole = around % 2 == 1;
            oriented(p.pts.clone(), if hole { op.climb } else { !op.climb })
        })
        .collect();
    for z in depths(&deep) {
        for (p, pts) in op.paths.iter().filter(|p| p.pts.len() >= 2).zip(&lines) {
            e.go_to(pts[0][0], pts[0][1], z);
            walk(e, pts, p.closed, z, op, None, None);
            e.retract();
        }
    }
}

/// The thread's depth across: as given, or the usual 60 degree thread's for its pitch.
pub fn thread_depth(op: &Op) -> f64 {
    if op.thread_depth > 0.0 {
        op.thread_depth
    } else {
        0.6134 * op.thread_pitch
    }
}

/// A shape's middle and its radius: a circle's own, or the mean of its box's half sides.
fn round_of(p: &Path) -> Option<(P, f64)> {
    let (lo, hi) = bbox(std::slice::from_ref(p))?;
    Some(([(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0], ((hi[0] - lo[0]) + (hi[1] - lo[1])) / 4.0))
}

/// Thread milling, round each closed shape taken as the thread's outside diameter: in a hole, the
/// tool goes down the middle, out to the thread, and climbs a helix a pitch a turn to the top; round
/// a post, it comes in from outside the same way. Passes share the thread's depth, the last one
/// at the full depth: out to the outside diameter in a hole, in to the root round a post.
/// Right-hand threads turn counterclockwise going up; left-hand ones the other way.
fn thread(e: &mut Emit, op: &Op) -> Result<(), String> {
    if op.thread_pitch <= 0.0 {
        return Err(crate::i18n::tr("The thread needs a pitch above zero.").into());
    }
    let r_tool = op.tool.dia / 2.0;
    let depth = thread_depth(op);
    let passes = op.thread_passes.max(1);
    let (top, bottom) = (-op.start_depth, -op.cut_depth);
    if bottom >= top {
        return Err(crate::i18n::tr("Cut depth must be deeper than start depth.").into());
    }
    let turn = if op.thread_left { -1.0 } else { 1.0 };
    for p in op.paths.iter().filter(|p| p.closed && p.pts.len() >= 3) {
        let Some((c, r)) = round_of(p) else { continue };
        if op.thread_inside && r - depth - r_tool <= 0.0 {
            return Err(tf!("The tool is too wide for this hole: its thread needs a tool under {} across.", trim(2.0 * (r - depth))));
        }
        for k in 1..=passes {
            let share = k as f64 / passes as f64;
            // The way round the tool's middle takes at this pass.
            let ring = if op.thread_inside { r - depth + depth * share - r_tool } else { r - depth * share + r_tool };
            let turns = ((top - bottom) / op.thread_pitch).ceil().max(1.0);
            let steps = (turns * 72.0) as usize;
            let a0 = 0.0f64;
            let at = |a: f64, rad: f64| [c[0] + rad * a.cos(), c[1] + rad * a.sin()];
            // In: down the middle of a hole, or beside a post; then across to the ring at the bottom.
            let start = at(a0, ring);
            let (enter_x, enter_y) = if op.thread_inside {
                (c[0], c[1])
            } else {
                let q = at(a0, ring + r_tool + op.tool.dia);
                (q[0], q[1])
            };
            e.go_to(enter_x, enter_y, bottom);
            e.feed(start[0], start[1], bottom);
            for s in 1..=steps {
                let t = s as f64 / steps as f64;
                let a = a0 + turn * std::f64::consts::TAU * turns * t;
                let q = at(a, ring);
                e.feed(q[0], q[1], (bottom + (top - bottom) * t).min(top));
            }
            // Out the same way: to the middle, or away from the post.
            let end = e.last();
            if op.thread_inside {
                e.feed(c[0], c[1], end[2]);
            } else {
                let a = (end[1] - c[1]).atan2(end[0] - c[0]);
                let q = at(a, ring + r_tool + op.tool.dia);
                e.feed(q[0], q[1], end[2]);
            }
            e.retract();
        }
    }
    Ok(())
}

/// Photo V-carve: the picture as parallel grooves, deeper and wider where it is darker
/// (crate::photo). Chosen shapes, when there are any, keep the carving inside them.
fn photo(e: &mut Emit, op: &Op, model: Option<&Grid>) -> Result<(), String> {
    let Some(src) = &op.photo else {
        return Err(crate::i18n::tr("Choose a picture placed on the job to carve.").into());
    };
    if op.tool.kind != crate::relief::ToolKind::VBit || op.tool.angle < FLAT_TOOL_ANGLE {
        return Err(crate::i18n::tr("A photo V-carve needs a V-bit: its grooves get wider as they go deeper.").into());
    }
    let depth = op.cut_depth - op.start_depth;
    if depth <= 0.0 {
        return Err(crate::i18n::tr("Cut depth must be deeper than start depth.").into());
    }
    let auto = if src.sketch { crate::sketch::spacing_for } else { crate::photo::spacing_for };
    let spacing = if op.stepover > 0.0 { op.stepover } else { auto(depth, op.tool.angle) };
    let mut src = src.clone();
    let shades = if src.from_model {
        let Some(grid) = model else {
            return Err(crate::i18n::tr("Create a 3D shape on the Modeling tab first.").into());
        };
        (src.at, src.size) = crate::sketch::model_source(grid);
        std::sync::Arc::new(crate::sketch::shades_of_model(grid))
    } else {
        crate::photo::shades(&src.file)?
    };
    let shapes: Vec<&Path> = op.paths.iter().filter(|p| p.closed).collect();
    // Worked out with the picture upright, then turned as it is on the job.
    let middle = [src.at[0] + src.size[0] / 2.0, src.at[1] + src.size[1] / 2.0];
    let turn = if src.from_model { 0.0 } else { src.angle };
    let place = |p: P| if turn == 0.0 { p } else { crate::photo::turned(p, middle, turn) };
    let inside = |p: P| shapes.is_empty() || crate::geom::inside_even_odd(shapes.iter().copied(), place(p));
    let top = -op.start_depth;
    let along = op.raster_angle - turn;
    let runs = if src.sketch {
        crate::sketch::strokes(&src, &shades, depth, spacing, along, &inside)
    } else {
        crate::photo::grooves(&src, &shades, depth, spacing, along, &inside).concat()
    };
    let runs = runs.into_iter().map(|run| run.into_iter().map(|(p, d)| (place(p), d)).collect::<Vec<_>>());
    for run in runs {
        let (first, d) = run[0];
        e.go_to(first[0], first[1], top - d);
        for &(p, d) in &run[1..] {
            e.feed(p[0], p[1], top - d);
        }
        e.retract();
    }
    Ok(())
}

/// The widest distance from the edge of a shape to its middle.
pub fn widest_inside(paths: &[Path]) -> f64 {
    Field::build(paths, 0.0, 500).map_or(0.0, |f| f.d.iter().copied().fold(0.0f32, f32::max) as f64)
}

/// Short tool marks in rows, of varying depth and length, for a hand-carved surface.
fn texture(e: &mut Emit, op: &Op, job: &JobSize) {
    let field = Field::build(&op.paths, op.tool.dia, 700);
    let (lo, hi) = bbox(&op.paths).unwrap_or(([0.0, 0.0], [job.width, job.height]));
    let inset = op.boundary_offset;
    let inside = |x: f64, y: f64| match &field {
        Some(f) => f.sample(x, y) >= inset,
        None => x >= inset && y >= inset && x <= job.width - inset && y <= job.height - inset,
    };
    let mut seed = 0x2545_F491u64;
    let mut random = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % 10_000) as f64 / 10_000.0
    };
    let step = step_of(op).max(1e-3);
    let (cut_lo, cut_hi) = (op.tex_cut[0].min(op.tex_cut[1]), op.tex_cut[0].max(op.tex_cut[1]));
    let (len_lo, len_hi) = (op.tex_length[0].min(op.tex_length[1]).max(step), op.tex_length[0].max(op.tex_length[1]).max(step));
    let sample = (len_lo / 8.0).max(1e-3);
    for (start, dir, len) in scan_rows(lo, hi, op.raster_angle, step) {
        let mut u = random() * len_lo;
        while u < len {
            let stroke = len_lo + (len_hi - len_lo) * random();
            let deep = cut_lo + (cut_hi - cut_lo) * random();
            let n = (stroke / sample).ceil().max(2.0) as usize;
            let point = |t: f64| {
                let v = u + stroke * t;
                [start[0] + dir[0] * v, start[1] + dir[1] * v]
            };
            if (0..=n).all(|i| {
                let p = point(i as f64 / n as f64);
                inside(p[0], p[1])
            }) {
                let first = point(0.0);
                e.go_to(first[0], first[1], -op.start_depth);
                for i in 1..=n {
                    let t = i as f64 / n as f64;
                    let p = point(t);
                    e.feed(p[0], p[1], -op.start_depth - deep * (std::f64::consts::PI * t).sin());
                }
                e.retract();
            }
            u += stroke * (1.0 - op.tex_variation.clamp(0.0, 0.9) * random());
        }
    }
}

/// Sweeps the last selected shape, as a cross-section, along the others.
/// A moulding's profile and its rails. The profile is the last shape picked, or with
/// `moulding_auto` the one most like a cross-section: an open line before a closed one, and of
/// those the smallest across.
pub fn moulding_parts(op: &Op) -> Option<(&Path, Vec<&Path>)> {
    if op.paths.len() < 2 {
        return None;
    }
    let at = if op.moulding_auto {
        let size = |p: &Path| bbox([p]).map_or(f64::MAX, |(lo, hi)| (hi[0] - lo[0]).hypot(hi[1] - lo[1]));
        (0..op.paths.len()).min_by(|a, b| {
            let (pa, pb) = (&op.paths[*a], &op.paths[*b]);
            pa.closed.cmp(&pb.closed).then(size(pa).total_cmp(&size(pb)))
        })?
    } else {
        op.paths.len() - 1
    };
    let rails = op.paths.iter().enumerate().filter(|(i, _)| *i != at).map(|(_, p)| p).collect();
    Some((&op.paths[at], rails))
}

/// The strip each rail of a moulding covers: its two edges, half the profile's width either side.
pub fn moulding_band(op: &Op) -> Vec<[Vec<P>; 2]> {
    let Some((profile, rails)) = moulding_parts(op) else { return Vec::new() };
    let Some((lo, hi)) = bbox([profile]) else { return Vec::new() };
    let half = (hi[0] - lo[0]) / 2.0;
    rails
        .into_iter()
        .filter(|r| r.pts.len() >= 2)
        .map(|rail| {
            let mut route = rail.pts.clone();
            if rail.closed {
                route.push(route[0]);
            }
            [beside_route(&route, rail.closed, half), beside_route(&route, rail.closed, -half)]
        })
        .collect()
}

/// A route moved `shift` to its left, each corner mitred so both sides keep their distance (a
/// very sharp corner is held to four times the distance). `closed`: the route's last point is its
/// first again, and that corner is mitred too.
fn beside_route(route: &[P], closed: bool, shift: f64) -> Vec<P> {
    let normal = |a: P, b: P| {
        let len = (b[0] - a[0]).hypot(b[1] - a[1]).max(crate::geom::NIL);
        [-(b[1] - a[1]) / len, (b[0] - a[0]) / len]
    };
    let n = route.len();
    (0..n)
        .map(|i| {
            let before = if i > 0 {
                Some(normal(route[i - 1], route[i]))
            } else if closed && n > 2 {
                Some(normal(route[n - 2], route[0]))
            } else {
                None
            };
            let after = if i + 1 < n {
                Some(normal(route[i], route[i + 1]))
            } else if closed && n > 2 {
                Some(normal(route[0], route[1]))
            } else {
                None
            };
            let m = match (before, after) {
                (Some(a), Some(b)) => {
                    let k = 1.0 / (1.0 + a[0] * b[0] + a[1] * b[1]).max(0.125);
                    [(a[0] + b[0]) * k, (a[1] + b[1]) * k]
                }
                (Some(a), None) | (None, Some(a)) => a,
                (None, None) => [0.0, 0.0],
            };
            [route[i][0] + m[0] * shift, route[i][1] + m[1] * shift]
        })
        .collect()
}

fn moulding(e: &mut Emit, op: &Op) {
    let Some((profile, rails)) = moulding_parts(op) else { return };
    let Some((lo, hi)) = bbox([profile]) else { return };
    let width = (hi[0] - lo[0]).max(crate::geom::NEAR);
    let step = step_of(op);
    let across = (width / step).ceil().max(1.0) as usize;
    let height_at = |u: f64| -> f64 {
        // The top of the cross-section at this position across it.
        let x = lo[0] + u;
        let mut top: Option<f64> = None;
        for (a, b) in profile.segments() {
            if (a[0] <= x) != (b[0] <= x) {
                let y = a[1] + (x - a[0]) / (b[0] - a[0]) * (b[1] - a[1]);
                top = Some(top.map_or(y, |t: f64| t.max(y)));
            }
        }
        top.unwrap_or(hi[1])
    };
    let surface = |u: f64| -(op.gap + hi[1] - height_at(u.clamp(1e-6, width - crate::geom::NEAR)));
    for rail in rails.iter().filter(|r| r.pts.len() >= 2) {
        let mut route = rail.pts.clone();
        if rail.closed {
            route.push(route[0]);
        }
        for row in 0..=across {
            let u = width * row as f64 / across as f64;
            let shift = u - width / 2.0;
            let z = surface(u);
            let forward = row % 2 == 0;
            // Each row the rail moved across, its corners mitred.
            let beside = beside_route(&route, rail.closed, shift);
            let order: Vec<usize> = if forward { (0..route.len()).collect() } else { (0..route.len()).rev().collect() };
            for (k, i) in order.into_iter().enumerate() {
                let [x, y] = beside[i];
                if k == 0 {
                    e.go_to(x, y, z);
                } else {
                    e.feed(x, y, z);
                }
            }
            e.retract();
        }
    }
}

/// Where 3D finishing with `tool` still has something to take after `before`, a larger tool:
/// cells where the smaller tool's tip goes deeper than the larger one's by more than 1% of its
/// diameter, grown by its radius so the passes run into what was finished already. Other CAM
/// programs' rest machining works from the same comparison of the two tools.
///
/// `floor`: how deep both of them go at most, for roughing at that level.
fn rest_cells(theirs: &Grid, tip: &Grid, tool: &Tool, floor: f32) -> Vec<bool> {
    let tol = (tool.dia * 0.01).max(tip.cell * 0.05);
    let left = |mine: f32, theirs: f32| (theirs.max(floor) - mine.max(floor)) as f64 > tol;
    let mark: Vec<bool> = tip.data.iter().zip(&theirs.data).map(|(mine, theirs)| left(*mine, *theirs)).collect();
    grow_marks(&mark, tip.nx, tip.ny, (tool.dia / 2.0 / tip.cell).ceil() as usize)
}

fn machine_model(e: &mut Emit, op: &Op, surface: &Grid, top: f64, job: &JobSize) {
    let tip = tool_surface(surface, op.tool.kind, op.tool.dia, op.tool.angle);
    let step = step_of(op).max(surface.cell);
    let allow = op.allowance;
    let along = surface.cell;
    let at = |x: f64, y: f64| tip.sample(x, y) as f64 - top + allow;
    let rect = [Path::closed(crate::geom::rect([job.width / 2.0, job.height / 2.0], job.width, job.height, 0.0))];
    let limits: &[Path] = if op.paths.is_empty() || op.boundary == Boundary::Material { &rect } else { &op.paths };
    let margin = op.boundary_offset.max(0.0) + op.tool.dia;
    let Some(field) = Field::build(limits, margin, 800) else { return };
    let offset = op.boundary_offset;
    let inside = |x: f64, y: f64| field.sample(x, y) >= -offset && (0.0..=job.width).contains(&x) && (0.0..=job.height).contains(&y);
    // The field was built from these limits, so they have a box.
    let (lo, hi) = bbox(limits).unwrap();
    let lo = [lo[0] - offset, lo[1] - offset];
    let hi = [hi[0] + offset, hi[1] + offset];
    let mut levels: Vec<Option<f64>> = Vec::new();
    if op.kind == OpKind::Rough3D && op.z_level {
        let lowest = tip.data.iter().copied().fold(f32::MAX, f32::min) as f64 - top + allow;
        let n = pass_count(0.0, -lowest, op.tool.pass_depth);
        levels.extend((1..=n).map(|i| Some(lowest * i as f64 / n as f64)));
    } else {
        levels.push(None);
    }
    // After larger tools: only what they couldn't reach, at each level.
    let theirs = op.last_clearance().filter(|_| op.rest_only).map(|before| tool_surface(surface, before.kind, before.dia, before.angle));
    let rests: Vec<Option<Vec<bool>>> = levels
        .iter()
        .map(|level| {
            let floor = level.map_or(f32::MIN, |l| (l + top - allow) as f32);
            theirs.as_ref().map(|theirs| rest_cells(theirs, &tip, &op.tool, floor))
        })
        .collect();
    let in_rest = |li: usize, x: f64, y: f64| {
        rests[li].as_ref().is_none_or(|m| {
            let (ix, iy) = (
                (x / tip.cell).round().clamp(0.0, (tip.nx - 1) as f64) as usize,
                (y / tip.cell).round().clamp(0.0, (tip.ny - 1) as f64) as usize,
            );
            m[iy * tip.nx + ix]
        })
    };
    let boundary_ring = |e: &mut Emit| {
        for pts in field.contours(-offset) {
            let (x0, y0) = (pts[0][0], pts[0][1]);
            e.go_to(x0, y0, at(x0, y0));
            for p in pts.iter().chain(std::iter::once(&pts[0])) {
                e.feed(p[0], p[1], at(p[0], p[1]));
            }
            e.retract();
        }
    };
    let angle = if op.raster_along_x { op.raster_angle } else { op.raster_angle + 90.0 };
    // Rest machining works in rows, which can stop and start where there is something left.
    let offset_strategy = op.kind == OpKind::Finish3D && !op.raster && theirs.is_none();
    if op.kind == OpKind::Rough3D && op.profile_pass == ProfilePass::First && theirs.is_none() {
        boundary_ring(e);
    }
    let depth_first = op.kind == OpKind::Rough3D && op.z_level && op.depth_first && levels.len() > 1 && !offset_strategy;
    let cell_of = |x: f64, y: f64| {
        let (ix, iy) = (
            (x / tip.cell).round().clamp(0.0, (tip.nx - 1) as f64) as usize,
            (y / tip.cell).round().clamp(0.0, (tip.ny - 1) as f64) as usize,
        );
        iy * tip.nx + ix
    };
    // One level's rows, in a region of the grid when one is given.
    let rows_at = |e: &mut Emit, li: usize, above: f64, region: Option<&Vec<bool>>| {
        let level = levels[li];
        let mut forward = true;
        for row in scan_rows(lo, hi, angle, step) {
            let needed = |x: f64, y: f64| {
                inside(x, y)
                    && in_rest(li, x, y)
                    && (level.is_none() || at(x, y) < above - crate::geom::NEAR)
                    && region.is_none_or(|m| m[cell_of(x, y)])
            };
            let mut spans = row_spans(row, along, &needed);
            if spans.is_empty() {
                continue;
            }
            if !forward {
                spans.reverse();
            }
            for (a, b) in spans {
                let (from, to) = if forward { (a, b) } else { (b, a) };
                let z_of = |x: f64, y: f64| level.map_or(at(x, y), |l| at(x, y).max(l));
                e.go_to(from[0], from[1], z_of(from[0], from[1]));
                let d = (to[0] - from[0]).hypot(to[1] - from[1]);
                let parts = ((d / along).ceil() as usize).max(1);
                for k in 1..=parts {
                    let t = k as f64 / parts as f64;
                    let (x, y) = (from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t);
                    e.feed(x, y, z_of(x, y));
                }
                e.retract();
            }
            forward = !forward;
        }
    };
    // The separate parts of what level `li` has to cut, within `within` when given: each the
    // grid cells it holds, joined side by side.
    let regions = |within: Option<&Vec<bool>>, li: usize| -> Vec<Vec<usize>> {
        // From the top of the material: what's already at it needs nothing.
        // Only the last level is None (the model's own surface), so the one above any level is a height.
        let above = if li == 0 { 0.0 } else { levels[li - 1].unwrap() };
        let (nx, ny) = (tip.nx, tip.ny);
        let wanted = |c: usize| {
            let (x, y) = ((c % nx) as f64 * tip.cell, (c / nx) as f64 * tip.cell);
            within.is_none_or(|m| m[c]) && inside(x, y) && in_rest(li, x, y) && at(x, y) < above - crate::geom::NEAR
        };
        let mut seen = vec![false; nx * ny];
        let mut out = Vec::new();
        for start in 0..nx * ny {
            if seen[start] || !wanted(start) {
                continue;
            }
            let (mut part, mut queue) = (Vec::new(), vec![start]);
            seen[start] = true;
            while let Some(c) = queue.pop() {
                part.push(c);
                let (x, y) = (c % nx, c / nx);
                let around = [(x > 0).then(|| c - 1), (x + 1 < nx).then(|| c + 1), (y > 0).then(|| c - nx), (y + 1 < ny).then(|| c + nx)];
                for n in around.into_iter().flatten() {
                    if !seen[n] && wanted(n) {
                        seen[n] = true;
                        queue.push(n);
                    }
                }
            }
            out.push(part);
        }
        out
    };
    // Takes out the region nearest the tool.
    let nearest_region = |e: &Emit, list: &mut Vec<Vec<usize>>| -> Option<Vec<usize>> {
        let last = e.last();
        let near = |part: &Vec<usize>| {
            part.iter()
                .map(|c| ((c % tip.nx) as f64 * tip.cell - last[0]).hypot((c / tip.nx) as f64 * tip.cell - last[1]))
                .fold(f64::MAX, f64::min)
        };
        let k = (0..list.len()).min_by(|a, b| near(&list[*a]).total_cmp(&near(&list[*b])))?;
        Some(list.swap_remove(k))
    };
    for li in 0..levels.len() {
        // Only the last level is None, so the one above any level is a height.
        let above = if li == 0 { top.max(0.0) } else { levels[li - 1].unwrap() };
        if offset_strategy {
            let mut ring_level = -offset;
            loop {
                let rings = field.contours(ring_level);
                if rings.is_empty() {
                    break;
                }
                for pts in rings {
                    let pts = oriented(pts, op.climb);
                    let (x0, y0) = (pts[0][0], pts[0][1]);
                    e.go_to(x0, y0, at(x0, y0));
                    let n = pts.len();
                    for i in 1..=n {
                        let (a, b) = (pts[i - 1], pts[i % n]);
                        let d = (b[0] - a[0]).hypot(b[1] - a[1]);
                        let parts = ((d / along).ceil() as usize).max(1);
                        for k in 1..=parts {
                            let t = k as f64 / parts as f64;
                            let (x, y) = (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t);
                            e.feed(x, y, at(x, y));
                        }
                    }
                    e.retract();
                }
                ring_level += step;
            }
            continue;
        }
        if depth_first {
            break;
        }
        rows_at(e, li, above, None);
    }
    // Depth first: a region of the first level, then each separate part of it still to cut one
    // level down, the nearest first, each down to the bottom before the next, and so on.
    if depth_first {
        let mut frames: Vec<(usize, Vec<Vec<usize>>)> = vec![(0, regions(None, 0))];
        let mut member = vec![false; tip.nx * tip.ny];
        while let Some((li, mut siblings)) = frames.pop() {
            let Some(next) = nearest_region(e, &mut siblings) else { continue };
            frames.push((li, siblings));
            for c in &next {
                member[*c] = true;
            }
            // Only the last level is None (the model's own surface), so the one above any level is a height.
            let above = if li == 0 { 0.0 } else { levels[li - 1].unwrap() };
            rows_at(e, li, above, Some(&member));
            let below = if li + 1 < levels.len() { regions(Some(&member), li + 1) } else { Vec::new() };
            for c in &next {
                member[*c] = false;
            }
            if !below.is_empty() {
                frames.push((li + 1, below));
            }
        }
    }
    if op.kind == OpKind::Rough3D && op.profile_pass == ProfilePass::Last && theirs.is_none() {
        boundary_ring(e);
    }
}

pub struct JobSize {
    pub width: f64,
    pub height: f64,
    pub thickness: f64,
}

/// Builds the moves of a cutting path; returns an explanation when it can't be made.
pub fn generate(op: &Op, machine: Machine, job: &JobSize, model: Option<&Grid>) -> Result<Vec<Move>, String> {
    if !op.paths.iter().all(|p| crate::geom::sane(&p.pts)) || !op.sane_settings() {
        return Err(crate::i18n::tr("This toolpath has impossible numbers: the file may be damaged.").into());
    }
    if op.tool.dia <= 0.0 {
        return Err(crate::i18n::tr("The tool's diameter must be more than zero.").into());
    }
    if op.tool.feed <= 0.0 || op.tool.plunge <= 0.0 {
        return Err(crate::i18n::tr("The tool's feed and plunge rates must be more than zero.").into());
    }
    if op.tool.rpm < 0.0 {
        return Err(crate::i18n::tr("The tool's spindle speed can't be below zero.").into());
    }
    if op.kind == OpKind::Pocket && (step_of(op) <= 0.0 || step_of(op) > op.tool.dia) {
        return Err(crate::i18n::tr("The stepover must be more than zero and no more than the tool's diameter.").into());
    }
    if op.kind == OpKind::Profile && op.tabs && op.tab_length <= 0.0 {
        return Err(crate::i18n::tr("The tabs need a length of more than zero.").into());
    }
    if op.kind.uses_model() {
        if model.is_none() {
            return Err(crate::i18n::tr("Create a 3D shape on the Modeling tab first.").into());
        }
    } else if op.paths.is_empty() && !matches!(op.kind, OpKind::Texture | OpKind::Photo) {
        return Err(crate::i18n::tr("Select the shapes to cut in the 2D view first.").into());
    }
    let needs_closed = matches!(op.kind, OpKind::Pocket | OpKind::VCarve | OpKind::Prism);
    if needs_closed && !op.paths.iter().any(|p| p.closed) {
        return Err(crate::i18n::tr("This cut needs closed shapes. The selection only has open lines.").into());
    }
    if op.kind == OpKind::Moulding && op.paths.len() < 2 {
        return Err(crate::i18n::tr("Select the drive rail first, then the profile shape last.").into());
    }
    if op.tool.dia <= 0.0 {
        return Err(crate::i18n::tr("The tool needs a diameter above zero.").into());
    }
    if op.kind == OpKind::Chamfer {
        if !matches!(op.tool.kind, ToolKind::VBit | ToolKind::Engraving) {
            return Err(crate::i18n::tr("A chamfer is cut with a V-bit. Select one for this toolpath.").into());
        }
        if op.chamfer_width <= 0.0 {
            return Err(crate::i18n::tr("The chamfer needs a width above zero.").into());
        }
        if op.chamfer_width > op.tool.dia / 2.0 {
            return Err(tf!("This V-bit can cut a chamfer {} wide at most.", trim(op.tool.dia / 2.0)));
        }
    }
    if op.kind == OpKind::Flute && op.cut_depth <= op.start_depth {
        return Err(crate::i18n::tr("The flute depth must be deeper than the start depth.").into());
    }
    if op.kind == OpKind::Drill && op.cut_depth <= op.start_depth {
        return Err(crate::i18n::tr("Cut depth must be deeper than start depth.").into());
    }
    let top = model.map_or(0.0, |g| machine.model_top(job.thickness, g.max() as f64));
    let project = if op.project && !op.kind.uses_model() { model } else { None };
    let same_spot = if op.tool.metric { SAME_SPOT_MM } else { SAME_SPOT_MM / 25.4 };
    let mut e = Emit { moves: Vec::new(), m: machine, project, top, same_spot };
    let home = machine.home;
    e.rapid(home);
    match op.kind {
        OpKind::Profile => profile_like(&mut e, op, op.side),
        OpKind::Engrave => engrave(&mut e, op),
        OpKind::Pocket => pocket(&mut e, op),
        OpKind::Drill => drill(&mut e, op),
        OpKind::VCarve | OpKind::Prism => vcarve(&mut e, op),
        OpKind::Texture => texture(&mut e, op, job),
        OpKind::Moulding => moulding(&mut e, op),
        OpKind::Flute => flute(&mut e, op),
        OpKind::Chamfer => chamfer(&mut e, op),
        OpKind::Thread => thread(&mut e, op)?,
        OpKind::Photo => photo(&mut e, op, model)?,
        OpKind::Rough3D | OpKind::Finish3D => {
            // Checked above: a toolpath that works from the model has one.
            if let Some(model) = model {
                machine_model(&mut e, op, model, top, job)
            }
        }
    }
    e.retract();
    e.rapid(home);
    if !e.moves.iter().any(|m| !m.rapid) {
        return Err(tf!("No path fits: the {} is too wide for these shapes.", op.tool.label().to_lowercase()));
    }
    Ok(e.moves)
}

/// The moves that cut and travel, without the trip out from the home position and back to it.
pub fn working_moves(moves: &[Move]) -> &[Move] {
    let Some(home) = moves.first().filter(|m| m.rapid) else { return moves };
    let mut end = moves.len();
    if end > 1 && moves[end - 1].rapid && moves[end - 1].p == home.p {
        end -= 1;
    }
    &moves[1..end]
}

/// The same, for a path whose exact arcs are known.
pub fn working_steps(steps: &[Step]) -> &[Step] {
    let home = match steps.first() {
        Some(Step::Straight(m)) if m.rapid => m.p,
        _ => return steps,
    };
    let mut end = steps.len();
    if end > 1 && matches!(steps[end - 1], Step::Straight(m) if m.rapid && m.p == home) {
        end -= 1;
    }
    &steps[1..end]
}

/// A toolpath as a machine file runs it: from the home position only if it's the first in the file,
/// and back to it only if it's the last. Between them the tool goes straight on to the next cut.
pub fn route_in_file(moves: &[Move], steps: Option<&[Step]>, home: [f64; 3], first: bool, last: bool) -> (Vec<Move>, Option<Vec<Step>>) {
    let stop = Move { p: home, rapid: true, join: false };
    let mut route = Vec::with_capacity(moves.len() + 2);
    if first {
        route.push(stop);
    }
    route.extend_from_slice(working_moves(moves));
    if last {
        route.push(stop);
    }
    let exact = steps.map(|steps| {
        let mut exact = Vec::with_capacity(steps.len() + 2);
        if first {
            exact.push(Step::Straight(stop));
        }
        exact.extend_from_slice(working_steps(steps));
        if last {
            exact.push(Step::Straight(stop));
        }
        exact
    });
    (route, exact)
}

/// The menu commands that switch plunge and retract drawing on and off.
pub const DRAW_PLUNGES_COMMAND: u32 = 32907;
pub const DRAW_RETRACTS_COMMAND: u32 = 32908;
/// Draw join moves, in purple (colour `0x800080`).
pub const DRAW_JOINS_COMMAND: u32 = 33776;

/// The sums a toolpath's depths were typed as; empty for a plain number.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Formulas {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub start_depth: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub cut_depth: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub allowance: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub flat_depth: String,
    /// A texture's Max. Cut Length, Max. Cut Depth and Stepover (`_tpdLengthFormula`, `_tpdDepthFormula`,
    /// `_tpdStepoverFormula`, read from version 4 on). Each of those is kept as a
    /// value with its smallest and largest share (`_Value`, `_MinRatio`, `_MaxRatio`), and the form
    /// shows the value as the maximum, so the sums set Burin's maximums.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub texture_length: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub texture_depth: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub stepover: String,
}

impl Formulas {
    fn texts(&self) -> [&String; 7] {
        [&self.start_depth, &self.cut_depth, &self.allowance, &self.flat_depth, &self.texture_length, &self.texture_depth, &self.stepover]
    }

    pub fn is_empty(&self) -> bool {
        self.texts().iter().all(|t| t.is_empty())
    }

    /// Works each one out again, setting the value it stands for. True if any value changed; the first
    /// sum that can't be worked out is returned instead, and nothing is changed.
    pub fn apply(&self, op: &mut Op, context: &crate::formula::Context) -> Result<bool, crate::formula::FormulaError> {
        let old = [op.start_depth, op.cut_depth, op.allowance, op.flat_depth, op.tex_length[1], op.tex_cut[1], op.stepover];
        let mut values = old;
        for (text, value) in self.texts().into_iter().zip(values.iter_mut()) {
            if !text.is_empty() {
                *value = crate::formula::evaluate(text, context)?;
            }
        }
        [op.start_depth, op.cut_depth, op.allowance, op.flat_depth, op.tex_length[1], op.tex_cut[1], op.stepover] = values;
        Ok(values != old)
    }

    /// Whether any of them uses this variable.
    pub fn uses(&self, name: &str) -> bool {
        self.texts().iter().any(|t| crate::formula::uses(t, name))
    }
}

/// What a move does, for drawing: each kind has its own colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveKind {
    Cut = 0,
    Rapid = 1,
    /// Cutting straight down.
    Plunge = 2,
    /// Fast, straight up.
    Retract = 3,
    /// At cutting speed from one cut to the next without lifting.
    Join = 4,
}

pub fn move_kind(from: [f64; 3], m: &Move) -> MoveKind {
    let still = (m.p[0] - from[0]).hypot(m.p[1] - from[1]) < crate::geom::SAME;
    if m.join && !m.rapid {
        return MoveKind::Join;
    }
    match (m.rapid, still) {
        (true, true) if m.p[2] > from[2] => MoveKind::Retract,
        (true, _) => MoveKind::Rapid,
        (false, true) if m.p[2] < from[2] => MoveKind::Plunge,
        (false, _) => MoveKind::Cut,
    }
}

/// One stretch of cutting: where the tool arrives by fast move, then everything until it next moves fast.
#[derive(Clone, Debug)]
pub struct Cut {
    pub toolpath: usize,
    pub number: usize,
    pub moves: Vec<Move>,
}

/// The stretches of cutting in a toolpath, in order.
pub fn cuts_of(moves: &[Move], toolpath: usize) -> Vec<Cut> {
    let mut cuts: Vec<Cut> = Vec::new();
    let mut open = false;
    let mut last: Option<[f64; 3]> = None;
    for m in working_moves(moves) {
        if m.rapid {
            open = false;
        } else {
            if !open {
                let number = cuts.len();
                cuts.push(Cut { toolpath, number, moves: vec![Move { p: last.unwrap_or(m.p), rapid: true, join: false }] });
                open = true;
            }
            if let Some(cut) = cuts.last_mut() {
                cut.moves.push(*m);
            }
        }
        last = Some(m.p);
    }
    cuts
}

/// A cut seen from above, for ordering: once round if it comes back to where it began.
fn seen_from_above(cut: &Cut, same_spot: f64) -> (Vec<P>, bool) {
    let mut pts: Vec<P> = Vec::with_capacity(cut.moves.len());
    for m in &cut.moves[1..] {
        let p = [m.p[0], m.p[1]];
        if pts.last().is_none_or(|l| (l[0] - p[0]).hypot(l[1] - p[1]) >= same_spot) {
            pts.push(p);
        }
    }
    if pts.is_empty() {
        pts.push([cut.moves[0].p[0], cut.moves[0].p[1]]);
    }
    let start = pts[0];
    match (3..pts.len()).find(|k| (pts[*k][0] - start[0]).hypot(pts[*k][1] - start[1]) < same_spot) {
        Some(k) => {
            pts.truncate(k);
            (pts, true)
        }
        None => (pts, false),
    }
}

/// Whether a part comes before another when no order was asked for: at the first toolpath they both
/// have cuts in, the earlier cut goes first; with none in common, the part in the earlier toolpath.
fn part_before(a: &[i64], b: &[i64]) -> bool {
    if let Some(k) = (0..a.len()).find(|k| a[*k] >= 0 && b[*k] >= 0) {
        return a[k] < b[k];
    }
    for k in 0..a.len() {
        if a[k] < 0 && b[k] >= 0 {
            return false;
        }
        if b[k] < 0 && a[k] >= 0 {
            return true;
        }
    }
    false
}

/// The order to make the cuts of several toolpaths in. With `by_part`, what lies inside a closed cut
/// stays with it, and within a part the toolpaths keep their order.
fn merge_order(cuts: &[Cut], toolpaths: usize, choices: OrderChoices, by_part: bool, from: [f64; 3], same_spot: f64) -> Vec<usize> {
    let shapes: Vec<(Vec<P>, bool)> = cuts.iter().map(|c| seen_from_above(c, same_spot)).collect();
    let items: Vec<Placed> = shapes.iter().map(placed).collect();
    let spot = [from[0], from[1]];
    if !by_part {
        let all: Vec<usize> = (0..cuts.len()).collect();
        return order_level(&items, &all, choices, spot);
    }
    let parent = holders(&shapes, &items);
    let top_of = |mut i: usize| {
        while let Some(p) = parent[i] {
            i = p;
        }
        i
    };
    let tops: Vec<usize> = (0..cuts.len()).filter(|i| parent[*i].is_none()).collect();
    let mut parts: Vec<Vec<usize>> = order_level(&items, &tops, choices, spot)
        .into_iter()
        .map(|t| {
            let mut part: Vec<usize> = (0..cuts.len()).filter(|i| top_of(*i) == t).collect();
            part.sort_by_key(|i| (cuts[*i].toolpath, cuts[*i].number));
            part
        })
        .collect();
    let none_chosen = !(choices.left_to_right || choices.bottom_to_top || choices.grid || choices.shortest);
    if none_chosen {
        let row = |part: &Vec<usize>| {
            let mut r = vec![-1i64; toolpaths];
            for i in part {
                let t = cuts[*i].toolpath;
                let n = cuts[*i].number as i64;
                if r[t] < 0 || r[t] > n {
                    r[t] = n;
                }
            }
            r
        };
        // One at a time: these comparisons don't make a strict ranking when parts share no toolpath.
        let mut sorted: Vec<(Vec<i64>, Vec<usize>)> = Vec::with_capacity(parts.len());
        for part in parts {
            let r = row(&part);
            let at = sorted.iter().position(|(other, _)| part_before(&r, other)).unwrap_or(sorted.len());
            sorted.insert(at, (r, part));
        }
        parts = sorted.into_iter().map(|(_, part)| part).collect();
    }
    parts.into_iter().flatten().collect()
}

/// The moves of several toolpaths as one, joined the way the tool gets to any other cut.
pub fn merged_moves(lists: &[&[Move]], choices: OrderChoices, by_part: bool, machine: Machine, metric: bool) -> Vec<Move> {
    let same_spot = if metric { SAME_SPOT_MM } else { SAME_SPOT_MM / 25.4 };
    let cuts: Vec<Cut> = lists.iter().enumerate().flat_map(|(t, moves)| cuts_of(moves, t)).collect();
    let order = merge_order(&cuts, lists.len(), choices, by_part, machine.home, same_spot);
    join_cuts(order.iter().map(|i| &cuts[*i]), machine, same_spot)
}

/// A toolpath's moves from one of its cuts on (counted from 0), reached the way any cut is.
pub fn moves_from_cut(moves: &[Move], first: usize, machine: Machine, metric: bool) -> Vec<Move> {
    let same_spot = if metric { SAME_SPOT_MM } else { SAME_SPOT_MM / 25.4 };
    let cuts = cuts_of(moves, 0);
    join_cuts(cuts.iter().skip(first), machine, same_spot)
}

/// Cuts one after another, from home and back, with the usual way between them.
pub fn join_cuts<'a>(cuts: impl IntoIterator<Item = &'a Cut>, machine: Machine, same_spot: f64) -> Vec<Move> {
    let safe = machine.safe_z;
    let mut out = vec![Move { p: machine.home, rapid: true, join: false }];
    let mut at = machine.home;
    for cut in cuts {
        let entry = cut.moves[0].p;
        let apart = (at[0] - entry[0]).powi(2) + (at[1] - entry[1]).powi(2) + (at[2] - entry[2]).powi(2);
        if apart >= 0.00000001 {
            if at[2] < safe && (at[0] - entry[0]).hypot(at[1] - entry[1]) < same_spot {
                out.push(Move { p: entry, rapid: false, join: false });
            } else {
                if at[2] < safe {
                    out.push(Move { p: [at[0], at[1], safe], rapid: true, join: false });
                }
                out.push(Move { p: [entry[0], entry[1], safe], rapid: true, join: false });
                if entry[2] != safe {
                    out.push(Move { p: entry, rapid: true, join: false });
                }
            }
        }
        out.extend_from_slice(&cut.moves[1..]);
        at = cut.moves[cut.moves.len() - 1].p;
    }
    if at[2] < safe {
        out.push(Move { p: [at[0], at[1], safe], rapid: true, join: false });
    }
    out.push(Move { p: machine.home, rapid: true, join: false });
    out
}

/// The usual allowance: time spent cutting and lifting counts this many times over.
pub const TIME_ALLOWANCE: f64 = 2.0;
/// The speed of fast moves it assumes unless told otherwise, in millimetres a minute (100 a second).
pub const RAPID_RATE_MM: f64 = 6000.0;

/// Estimated machining time, in seconds: cuts, plunges and lifts with the allowance, then fast moves
/// and pauses as they are. Lifts go at the fast rate.
pub fn estimate_seconds(moves: &[Move], tool: &Tool, rapid_rate: f64, dwell: f64) -> f64 {
    estimate_with(moves, tool, rapid_rate, dwell, None)
}

/// The same, with the moves near tight corners at their lower rate (`slow_corners`).
pub fn estimate_with(moves: &[Move], tool: &Tool, rapid_rate: f64, dwell: f64, slow: Option<&SlowMoves>) -> f64 {
    let (mut working, mut fast, mut paused) = (0.0, 0.0, 0.0);
    for (i, w) in moves.windows(2).enumerate() {
        let (a, b) = (w[0].p, w[1].p);
        let flat = (b[0] - a[0]).hypot(b[1] - a[1]);
        let rise = b[2] - a[2];
        let length = flat.hypot(rise);
        let minutes = |rate: f64| length / rate.max(1e-4);
        if w[1].rapid {
            if flat < crate::geom::SAME && rise > 0.0 {
                working += minutes(rapid_rate);
            } else {
                fast += minutes(rapid_rate);
            }
        } else {
            working += minutes(if flat < crate::geom::SAME && rise < 0.0 { tool.plunge } else { tool.feed * SlowMoves::share_at(slow, b) });
            if flat < crate::geom::SAME && moves.get(i + 2).is_some_and(|n| n.rapid) {
                paused += dwell;
            }
        }
    }
    (working * 60.0 * TIME_ALLOWANCE).trunc() + fast * 60.0 + paused
}

/// Machining time, in seconds, worked out the way a machine moves: each move at its rate (the
/// feed, the plunge, or the fast rate; never past `max_feed`, 0 for none), speeding up and slowing
/// down at `accel` (in the job's units a second squared), carrying its speed through gentle bends
/// and slowing for sharp ones, stopping where it turns back or pauses. Rates are a minute.
pub fn estimate_moving(
    moves: &[Move],
    tool: &Tool,
    rapid_rate: f64,
    max_feed: f64,
    accel: f64,
    dwell: f64,
    slow: Option<&SlowMoves>,
) -> f64 {
    if accel <= 0.0 {
        return estimate_with(moves, tool, rapid_rate, dwell, slow);
    }
    let cap = |r: f64| if max_feed > 0.0 { r.min(max_feed) } else { r };
    // Each move: its length, its top speed (a second) and its direction.
    let mut legs: Vec<(f64, f64, [f64; 3])> = Vec::new();
    let mut paused = 0.0;
    let mut stops: Vec<bool> = Vec::new();
    for (i, w) in moves.windows(2).enumerate() {
        let (a, b) = (w[0].p, w[1].p);
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if length < crate::geom::NIL {
            continue;
        }
        let flat = d[0].hypot(d[1]);
        let rate = if w[1].rapid {
            rapid_rate
        } else if flat < crate::geom::SAME && d[2] < 0.0 {
            cap(tool.plunge)
        } else {
            cap(tool.feed * SlowMoves::share_at(slow, b))
        };
        let pause = !w[1].rapid && flat < crate::geom::SAME && moves.get(i + 2).is_some_and(|n| n.rapid);
        if pause {
            paused += dwell;
        }
        legs.push((length, rate.max(1e-4) / 60.0, [d[0] / length, d[1] / length, d[2] / length]));
        stops.push(pause);
    }
    let n = legs.len();
    if n == 0 {
        return paused;
    }
    // The fastest speed through each joint: the slower leg's, less as the turn sharpens.
    let mut joint = vec![0.0; n + 1];
    for i in 1..n {
        let (u, w) = (legs[i - 1].2, legs[i].2);
        let cos = u[0] * w[0] + u[1] * w[1] + u[2] * w[2];
        let changes_kind = (legs[i - 1].1 - legs[i].1).abs() > crate::geom::SAME;
        joint[i] =
            if stops[i - 1] { 0.0 } else { legs[i - 1].1.min(legs[i].1) * cos.clamp(0.0, 1.0).powi(if changes_kind { 2 } else { 4 }) };
    }
    // What can be reached speeding up from the start, then slowing down to each stop.
    for i in 0..n {
        joint[i + 1] = joint[i + 1].min((joint[i] * joint[i] + 2.0 * accel * legs[i].0).sqrt());
    }
    for i in (0..n).rev() {
        joint[i] = joint[i].min((joint[i + 1] * joint[i + 1] + 2.0 * accel * legs[i].0).sqrt());
    }
    let mut time = paused;
    for (i, (length, top, _)) in legs.iter().enumerate() {
        let (u, w) = (joint[i], joint[i + 1]);
        let peak = ((2.0 * accel * length + u * u + w * w) / 2.0).sqrt();
        time += if peak <= *top {
            (2.0 * peak - u - w) / accel
        } else {
            let up = (top * top - u * u) / (2.0 * accel);
            let down = (top * top - w * w) / (2.0 * accel);
            (top - u) / accel + (top - w) / accel + (length - up - down).max(0.0) / top
        };
    }
    time
}

pub struct PostSettings {
    pub inches: bool,
    /// Where the machine's origin sits, in job coordinates.
    pub origin: [f64; 2],
    /// Added to Z: the thickness when zero is on the machine bed.
    pub z_shift: f64,
    /// Multiplies every length, when the output unit differs from the job's.
    pub scale: f64,
    /// When set, curves are written as true arcs, following them within this distance.
    pub arcs: Option<f64>,
    /// When set, written as `G64 P` at the top: how far LinuxCNC may round a corner to keep its
    /// speed. Without it, LinuxCNC rounds as far as it likes (its G-code reference, G64).
    pub blend: Option<f64>,
}

/// One cutting path ready for output.
pub struct PostPath<'a> {
    pub name: &'a str,
    pub tool: &'a Tool,
    pub moves: &'a [Move],
    /// Seconds to pause at the bottom of each drill pass.
    pub dwell: f64,
    /// The same path with its exact arcs, when another program's file gave them.
    pub steps: Option<&'a [Step]>,
    /// The toolpath's own notes, for `[TOOLPATH_NOTES]`.
    pub notes: &'a str,
    /// Moves near a tight corner to cut more slowly, and the share of the cutting rate they get.
    pub slow: Option<&'a SlowMoves>,
}

/// Slowing down in tight corners, a practice of other CAM programs (feed optimisation in Fusion 360
/// and HSM, for one): where the path turns sharply the cutter takes a wider bite, so the rate
/// drops near the corner. Off unless asked for.
pub const CORNER_TURN_DEGREES: f64 = 45.0;
/// The share of the cutting rate near a tight corner, at first.
pub const CORNER_RATE_SHARE: f64 = 0.5;

/// The corner tolerance offered for LinuxCNC's `G64 P`, in millimetres: what the person's own
/// LinuxCNC files use (`G64 P0.03`).
pub const BLEND_TOLERANCE_MM: f64 = 0.03;

/// Whether the built-in output with this index is plain G-code that LinuxCNC reads: GRBL and
/// Mach3 don't take `G64 P`.
pub fn post_takes_blend(index: usize) -> bool {
    POSTS.get(index).is_some_and(|p| p.0.starts_with("Generic"))
}
/// How far before and after the corner the rate stays down, in tool diameters.
pub const CORNER_REACH: f64 = 1.0;

/// The end points of the moves that cut slowly, and their share of the cutting rate.
#[derive(Clone, Debug, Default)]
pub struct SlowMoves {
    pub share: f64,
    pub ends: std::collections::HashSet<[u64; 3]>,
}

impl SlowMoves {
    fn key(p: [f64; 3]) -> [u64; 3] {
        [p[0].to_bits(), p[1].to_bits(), p[2].to_bits()]
    }

    /// The cutting rate's share for a move ending here.
    pub fn share_at(slow: Option<&SlowMoves>, p: [f64; 3]) -> f64 {
        slow.filter(|s| s.ends.contains(&Self::key(p))).map_or(1.0, |s| s.share)
    }
}

/// Splits the cutting moves near each tight corner so they can go slower. A corner is tight where
/// the way in over one tool radius and the way out over one tool radius differ by more than
/// `CORNER_TURN_DEGREES`, which also catches small curves drawn as many short moves. Only level
/// cuts count; ramps and plunges keep their own rate.
pub fn slow_corners(moves: &[Move], dia: f64, share: f64, reach: f64) -> (Vec<Move>, SlowMoves) {
    let mut out: Vec<Move> = Vec::with_capacity(moves.len());
    let mut slow = SlowMoves { share, ends: Default::default() };
    let level = |a: [f64; 3], b: &Move| {
        !b.rapid
            && (b.p[0] - a[0]).hypot(b.p[1] - a[1]) >= (b.p[2] - a[2]).abs() * 4.0
            && (b.p[0] - a[0]).hypot(b.p[1] - a[1]) > crate::geom::SAME
    };
    let mut i = 0;
    while i < moves.len() {
        // A run of level cuts from moves[i - 1] (its start point) through moves[j - 1].
        if i == 0 || !level(moves[i - 1].p, &moves[i]) {
            out.push(moves[i]);
            i += 1;
            continue;
        }
        let mut j = i;
        while j < moves.len() && level(moves[j - 1].p, &moves[j]) {
            j += 1;
        }
        let pts: Vec<[f64; 3]> = moves[i - 1..j].iter().map(|m| m.p).collect();
        let mut along = vec![0.0];
        for w in pts.windows(2) {
            along.push(along.last().copied().unwrap_or(0.0) + (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]));
        }
        let at = |d: f64| {
            let d = d.clamp(0.0, along.last().copied().unwrap_or(0.0));
            let k = along.partition_point(|a| *a < d).clamp(1, pts.len() - 1);
            let t = (d - along[k - 1]) / (along[k] - along[k - 1]).max(crate::geom::NIL);
            [pts[k - 1][0] + (pts[k][0] - pts[k - 1][0]) * t, pts[k - 1][1] + (pts[k][1] - pts[k - 1][1]) * t]
        };
        let r = dia / 2.0;
        let mut spans: Vec<(f64, f64)> = Vec::new();
        for k in 1..pts.len() - 1 {
            let (a, v, b) = (at(along[k] - r), pts[k], at(along[k] + r));
            let (u, w) = ([v[0] - a[0], v[1] - a[1]], [b[0] - v[0], b[1] - v[1]]);
            let (lu, lw) = (u[0].hypot(u[1]), w[0].hypot(w[1]));
            if lu < crate::geom::SAME || lw < crate::geom::SAME {
                continue;
            }
            let cos = ((u[0] * w[0] + u[1] * w[1]) / (lu * lw)).clamp(-1.0, 1.0);
            if cos.acos().to_degrees() > CORNER_TURN_DEGREES {
                let span = (along[k] - reach * dia, along[k] + reach * dia);
                match spans.last_mut() {
                    Some(last) if span.0 <= last.1 => last.1 = span.1,
                    _ => spans.push(span),
                }
            }
        }
        if spans.is_empty() {
            out.extend_from_slice(&moves[i..j]);
            i = j;
            continue;
        }
        let inside = |d: f64| spans.iter().any(|s| d > s.0 && d < s.1);
        for k in 1..pts.len() {
            let (d0, d1) = (along[k - 1], along[k]);
            // Cut this move where a slow span starts or ends inside it.
            let mut cuts: Vec<f64> =
                spans.iter().flat_map(|s| [s.0, s.1]).filter(|c| *c > d0 + crate::geom::SAME && *c < d1 - crate::geom::SAME).collect();
            cuts.sort_by(f64::total_cmp);
            cuts.push(d1);
            let mut from = d0;
            let orig = moves[i - 1 + k];
            for c in cuts {
                let t = (c - d0) / (d1 - d0).max(crate::geom::NIL);
                let p = if c >= d1 {
                    orig.p
                } else {
                    [
                        pts[k - 1][0] + (pts[k][0] - pts[k - 1][0]) * t,
                        pts[k - 1][1] + (pts[k][1] - pts[k - 1][1]) * t,
                        pts[k - 1][2] + (pts[k][2] - pts[k - 1][2]) * t,
                    ]
                };
                let m = Move { p, ..orig };
                if inside((from + c) / 2.0) {
                    slow.ends.insert(SlowMoves::key(p));
                }
                out.push(m);
                from = c;
            }
        }
        i = j;
    }
    (out, slow)
}

/// The machine file formats on offer: name, file extension, and whether it is in millimetres.
pub const POSTS: [(&str, &str, bool); 7] = [
    ("Generic G-code (inch) (*.nc)", "nc", false),
    ("Generic G-code (mm) (*.nc)", "nc", true),
    ("GRBL (mm) (*.gcode)", "gcode", true),
    ("GRBL (inch) (*.gcode)", "gcode", false),
    ("Mach3 (inch) (*.tap)", "tap", false),
    ("Mach3 (mm) (*.tap)", "tap", true),
    (crate::planetcnc::NAME, "gcode", true),
];

/// A name as it can stand inside a G-code comment: LinuxCNC refuses a file with one comment inside
/// another, and a tool's name often has brackets of its own.
fn in_comment(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            '(' => '[',
            ')' => ']',
            '\n' | '\r' => ' ',
            c => c,
        })
        .collect()
}

/// Plain G-code for a list of cutting paths.
pub fn gcode(paths: &[PostPath], post: &PostSettings) -> String {
    let mut s = String::new();
    let k = post.scale;
    let _ = writeln!(s, "(Written by Burin)");
    let _ = writeln!(s, "{} G90 G17", if post.inches { "G20" } else { "G21" });
    if let Some(p) = post.blend {
        let _ = writeln!(s, "G64 P{p:.4}");
    }
    let mut current: Option<&Tool> = None;
    for path in paths {
        let (tool, moves) = (path.tool, path.moves);
        let _ = writeln!(s, "(Toolpath: {})", in_comment(path.name));
        if current != Some(tool) {
            let name = in_comment(&tool.name);
            let _ = writeln!(s, "(Tool: {name})");
            let _ = writeln!(s, "M5\nM0 (Fit tool: {name})\nS{:.0} M3", tool.rpm);
            current = Some(tool);
        }
        let mut was_rapid = None;
        let mut feed = 0.0;
        let mut prev = moves.first().map_or([0.0; 3], |m| m.p);
        let steps: Vec<Step> = match (post.arcs, path.steps) {
            (Some(_), Some(exact)) => exact.to_vec(),
            (Some(tol), None) => fit_arcs(moves, tol),
            _ => moves.iter().map(|m| Step::Straight(*m)).collect(),
        };
        for (i, step) in steps.iter().enumerate() {
            let m = match step {
                Step::Straight(m) => m,
                Step::Arc { end, centre, counter_clockwise } => {
                    let (x, y, z) = ((end[0] - post.origin[0]) * k, (end[1] - post.origin[1]) * k, (end[2] + post.z_shift) * k);
                    let (ci, cj) = ((centre[0] - prev[0]) * k, (centre[1] - prev[1]) * k);
                    let wanted = tool.feed * k;
                    let _ = write!(s, "{} X{x:.4} Y{y:.4} Z{z:.4} I{ci:.4} J{cj:.4}", if *counter_clockwise { "G3" } else { "G2" });
                    if (wanted - feed).abs() > crate::geom::SAME {
                        let _ = write!(s, " F{wanted:.1}");
                        feed = wanted;
                    }
                    s.push('\n');
                    // The next straight move must name its own kind again.
                    was_rapid = None;
                    prev = *end;
                    continue;
                }
            };
            let (x, y, z) = ((m.p[0] - post.origin[0]) * k, (m.p[1] - post.origin[1]) * k, (m.p[2] + post.z_shift) * k);
            if m.rapid {
                if was_rapid != Some(true) {
                    s.push_str("G0 ");
                }
                let _ = writeln!(s, "X{x:.4} Y{y:.4} Z{z:.4}");
            } else {
                if was_rapid != Some(false) {
                    s.push_str("G1 ");
                }
                let flat = (m.p[0] - prev[0]).hypot(m.p[1] - prev[1]);
                let wanted =
                    if flat < (m.p[2] - prev[2]).abs() { tool.plunge } else { tool.feed * SlowMoves::share_at(path.slow, m.p) } * k;
                let _ = write!(s, "X{x:.4} Y{y:.4} Z{z:.4}");
                if (wanted - feed).abs() > crate::geom::SAME {
                    let _ = write!(s, " F{wanted:.1}");
                    feed = wanted;
                }
                s.push('\n');
                if path.dwell > 0.0 && flat < crate::geom::SAME && matches!(steps.get(i + 1), Some(Step::Straight(n)) if n.rapid) {
                    let _ = writeln!(s, "G4 P{:.2}", path.dwell);
                    was_rapid = None;
                    prev = m.p;
                    continue;
                }
            }
            was_rapid = Some(m.rapid);
            prev = m.p;
        }
    }
    s.push_str("M5\nM30\n");
    s
}

impl Op {
    /// Puts its settings in the other unit: `k` is what lengths are multiplied by, `metric`
    /// whether the new unit is the millimetre. Every field is named here, so that a new one
    /// can't be added without saying whether it is a length.
    pub fn change_units(&mut self, k: f64, metric: bool) {
        let Op {
            // Lengths and places on the job.
            passes,
            ramp_angle_limit,
            lead_radius,
            overcut,
            chamfer_width,
            start_depth,
            cut_depth,
            allowance,
            last_allowance,
            tab_length,
            tab_thickness,
            thread_pitch,
            thread_depth,
            tab_spots,
            ramp_distance,
            lead_distance,
            flat_depth,
            paths,
            last_thickness,
            raster_allowance,
            stepover,
            retract_gap,
            boundary_offset,
            tex_cut,
            tex_length,
            gap,
            // Tools keep their own unit: each is turned into the job's.
            tool,
            clearance_tool,
            more_clearance,
            // Hold lengths among other things.
            selector,
            photo,
            // Sums as they were typed: their text stays.
            formulas: _,
            // Angles in degrees, shares, seconds.
            ramp_angle: _,
            lead_angle: _,
            lead_sweep: _,
            raster_angle: _,
            flute_ramp: _,
            tex_variation: _,
            dwell: _,
            // Counts, choices, names.
            tab_count: _,
            thread_passes: _,
            ramp_kind: _,
            ramp_on_lead: _,
            ramp_by_angle: _,
            lead_circular: _,
            lead_out: _,
            order_choices: _,
            start_at: _,
            sharp_corners: _,
            flute_ends: _,
            kind: _,
            name: _,
            side: _,
            climb: _,
            last_pass: _,
            last_reverse: _,
            tabs: _,
            fewer_lifts: _,
            thread_inside: _,
            thread_left: _,
            chamfer_direction: _,
            depth_first: _,
            tabs_off_corners: _,
            ramp: _,
            lead: _,
            lead_by_angle: _,
            order: _,
            start_mid_span: _,
            project: _,
            raster: _,
            peck: _,
            raster_along_x: _,
            rest_only: _,
            adaptive: _,
            profile_pass: _,
            keep_exact: _,
            zigzag_open: _,
            open_either_way: _,
            moulding_auto: _,
            raster_second: _,
            clear_flat: _,
            retract_to_start: _,
            fill: _,
            hatch: _,
            cross_hatch: _,
            boundary: _,
            z_level: _,
            source: _,
            merged: _,
            notes: _,
            imported: _,
        } = self;
        for length in [
            ramp_angle_limit,
            lead_radius,
            overcut,
            chamfer_width,
            start_depth,
            cut_depth,
            allowance,
            last_allowance,
            tab_length,
            tab_thickness,
            thread_pitch,
            thread_depth,
            ramp_distance,
            lead_distance,
            flat_depth,
            last_thickness,
            raster_allowance,
            stepover,
            retract_gap,
            boundary_offset,
            gap,
        ]
        .into_iter()
        .chain(passes.iter_mut())
        .chain(tex_cut.iter_mut())
        .chain(tex_length.iter_mut())
        .chain(paths.iter_mut().flat_map(|p| p.pts.iter_mut()).flatten())
        .chain(tab_spots.iter_mut().flatten())
        {
            *length *= k;
        }
        *tool = tool.in_units(metric);
        *clearance_tool = clearance_tool.as_ref().map(|t| t.in_units(metric));
        *more_clearance = more_clearance.iter().map(|t| t.in_units(metric)).collect();
        if let Some(f) = selector {
            let VectorFilter {
                diameter,
                tolerance,
                open: _,
                closed: _,
                only_circles: _,
                circle_match: _,
                visible_layers: _,
                layers: _,
                associate: _,
            } = f;
            *diameter *= k;
            *tolerance *= k;
        }
        if let Some(p) = photo {
            let crate::photo::PhotoSource {
                at,
                size,
                file: _,
                angle: _,
                light_deep: _,
                contrast: _,
                from_model: _,
                sketch: _,
                detail: _,
                hatching: _,
            } = p;
            *at = [at[0] * k, at[1] * k];
            *size = [size[0] * k, size[1] * k];
        }
    }

    /// Whether its sizes, depths and speeds are numbers something could be cut with. A damaged
    /// file can hold any.
    fn sane_settings(&self) -> bool {
        fn sane(v: &serde_json::Value) -> bool {
            match v {
                serde_json::Value::Number(n) => !n.is_f64() || n.as_f64().is_some_and(|x| x.abs() <= 1e9),
                serde_json::Value::Array(list) => list.iter().all(sane),
                serde_json::Value::Object(fields) => fields.values().all(sane),
                _ => true,
            }
        }
        let settings = Op { paths: Vec::new(), ..self.clone() };
        serde_json::to_value(settings).is_ok_and(|v| sane(&v))
    }

    /// The clearing tools in the order they cut: the first one, then the smaller ones that are
    /// still bigger than the toolpath's own tool, largest first. Each clears where the one before
    /// it couldn't reach.
    pub fn clearing_chain(&self) -> Vec<Tool> {
        let Some(first) = &self.clearance_tool else { return Vec::new() };
        let mut more: Vec<&Tool> = self
            .more_clearance
            .iter()
            .filter(|t| t.dia < first.dia - crate::geom::SAME && t.dia > self.tool.dia + crate::geom::SAME)
            .collect();
        more.sort_by(|a, b| b.dia.total_cmp(&a.dia));
        more.dedup_by(|a, b| (a.dia - b.dia).abs() < crate::geom::SAME);
        std::iter::once(first).chain(more).cloned().collect()
    }

    /// How long the lead is: its distance, or for a circular lead set by angle, the arc of that
    /// angle on its radius (a quarter turn at most).
    pub fn lead_length(&self) -> f64 {
        if self.lead_circular && self.lead_by_angle && self.lead_radius > 0.0 {
            self.lead_radius * self.lead_sweep.clamp(0.0, 90.0).to_radians()
        } else {
            self.lead_distance
        }
    }

    /// The last clearing tool: the one whose leftovers this toolpath's own tool cuts.
    pub fn last_clearance(&self) -> Option<Tool> {
        self.clearing_chain().pop()
    }
}

pub fn blank_op(kind: OpKind, name: String, tool: Tool, depth: f64, paths: Vec<Path>) -> Op {
    let k = tool.dia / 0.25;
    let unit = if tool.metric { 25.4 } else { 1.0 };
    Op {
        passes: Vec::new(),
        ramp_kind: RampKind::Smooth,
        ramp_on_lead: false,
        ramp_by_angle: false,
        ramp_angle: default_ramp_angle(),
        ramp_angle_limit: 0.0,
        lead_circular: false,
        lead_angle: default_lead_angle(),
        lead_by_angle: false,
        lead_sweep: default_lead_sweep(),
        lead_radius: 0.5 * unit,
        lead_out: false,
        overcut: 0.0,
        order_choices: matches!(kind, OpKind::Profile | OpKind::Pocket | OpKind::Drill).then(OrderChoices::default),
        start_at: if kind == OpKind::Profile { StartAt::Optimize } else { StartAt::Keep },
        sharp_corners: false,
        selector: None,
        flute_ramp: default_flute_ramp(),
        flute_ends: FluteEnds::Both,
        chamfer_width: 0.125 * unit,
        photo: None,
        kind,
        name,
        start_depth: 0.0,
        cut_depth: depth,
        side: Side::Outside,
        climb: true,
        allowance: 0.0,
        last_pass: false,
        last_allowance: 0.0,
        last_reverse: false,
        tabs: false,
        tab_length: 0.5 * unit,
        tab_thickness: 0.125 * unit,
        tab_count: 4,
        tabs_off_corners: true,
        fewer_lifts: true,
        chamfer_direction: true,
        thread_pitch: if tool.metric { 1.5 } else { 1.0 / 16.0 },
        thread_inside: true,
        thread_depth: 0.0,
        thread_passes: 2,
        thread_left: false,
        depth_first: false,
        tab_spots: Vec::new(),
        ramp: false,
        ramp_distance: 1.0 * k,
        lead: false,
        lead_distance: 0.25 * k,
        order: Order::Nearest,
        start_mid_span: false,
        project: false,
        raster: false,
        flat_depth: 0.0,
        peck: false,
        raster_along_x: true,
        paths,
        clearance_tool: None,
        more_clearance: Vec::new(),
        rest_only: false,
        adaptive: false,
        raster_angle: 0.0,
        profile_pass: ProfilePass::Last,
        raster_allowance: 0.0,
        raster_second: false,
        clear_flat: false,
        last_thickness: 0.0,
        keep_exact: false,
        zigzag_open: false,
        open_either_way: false,
        moulding_auto: kind == OpKind::Moulding,
        stepover: if matches!(kind, OpKind::Finish3D | OpKind::Texture | OpKind::Engrave) {
            (tool.dia * tool.stepover).max(0.002 * unit)
        } else {
            0.0
        },
        retract_gap: 0.0,
        retract_to_start: true,
        dwell: 0.0,
        fill: false,
        hatch: false,
        cross_hatch: false,
        boundary: Boundary::Model,
        boundary_offset: 0.0,
        z_level: true,
        tex_cut: [0.08 * unit, 0.16 * unit],
        tex_length: [0.2 * unit, 0.4 * unit],
        tex_variation: 0.3,
        gap: 0.0,
        source: Vec::new(),
        merged: false,
        imported: false,
        notes: String::new(),
        formulas: Formulas::default(),
        tool,
    }
}

// Each kind of cut in a file of its own; what they share stays here.
#[path = "toolpath/leads.rs"]
mod leads;
#[path = "toolpath/pocket.rs"]
mod pocket;
#[path = "toolpath/profile.rs"]
mod profile;
#[path = "toolpath/vcarve.rs"]
mod vcarve;
use leads::*;
pub use pocket::*;
use profile::*;
pub use vcarve::*;

#[cfg(test)]
#[path = "toolpath/tests.rs"]
mod tests;
