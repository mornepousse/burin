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
    /// (`adaptive_paths`).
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
    /// until nothing is left. Off at first.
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

/// What is wrong with the heights the fast moves travel at. Heights count from the top of the
/// material, wherever the machine file's Z zero is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeightFault {
    /// A number that is no height at all: not a number, or without end.
    Impossible,
    /// The clearance height is not above the top of the material.
    ClearanceInMaterial,
    /// The home position is below the clearance height.
    HomeBelowClearance,
}

impl HeightFault {
    /// What to tell the person.
    pub fn text(self) -> &'static str {
        crate::i18n::tr(match self {
            HeightFault::Impossible => "The clearance height or the home position has an impossible number: the file may be damaged.",
            HeightFault::ClearanceInMaterial => "The clearance height is at or below the top of the material.",
            HeightFault::HomeBelowClearance => {
                "The home position is lower than the clearance height: going there could drag across the material."
            }
        })
    }
}

impl Machine {
    /// Everything wrong with the heights fast moves travel at; empty when they are safe. No
    /// toolpath is made while there is any: its fast moves would go through the material. The
    /// one rule, for the core and for the checks shown before saving.
    pub fn height_faults(&self) -> Vec<HeightFault> {
        let numbers =
            [self.safe_z, self.home[0], self.home[1], self.home[2], self.plunge_gap, self.gap_above, self.gap_below.unwrap_or(0.0)];
        if !numbers.iter().all(|v| v.is_finite()) {
            return vec![HeightFault::Impossible];
        }
        let mut faults = Vec::new();
        if self.safe_z <= 0.0 {
            faults.push(HeightFault::ClearanceInMaterial);
        }
        if self.home[2] < self.safe_z {
            faults.push(HeightFault::HomeBelowClearance);
        }
        faults
    }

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

/// How far below the material's top this toolpath goes; 0 when that depends on a 3D model. A
/// V-carve: as deep as its shapes are wide, held by the flat depth; `deepest_cut_in` also holds
/// it to the material, as the toolpath is.
pub fn deepest_cut(op: &Op) -> f64 {
    deepest_cut_in(op, f64::INFINITY)
}

/// The same, in material this thick.
pub fn deepest_cut_in(op: &Op, thickness: f64) -> f64 {
    match op.kind {
        OpKind::Rough3D | OpKind::Finish3D | OpKind::Moulding => 0.0,
        OpKind::VCarve => carve_depth(op, thickness),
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
    if let Some(fault) = machine.height_faults().first() {
        return Err(fault.text().into());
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
        OpKind::VCarve | OpKind::Prism => vcarve(&mut e, op, job),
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
        /// The least stepover the interface gives a tool, as a share of its diameter (less a
        /// little for rounding): a tool with less was not made here.
        const SMALLEST_TOOL_STEPOVER: f64 = 0.005 - 1e-9;
        /// A stepover, pass depth or pitch typed for one toolpath can be finer, but under this
        /// share of the tool's diameter it is no step: counting by it would never end.
        const SMALLEST_STEP_SHARE: f64 = 0.001;
        /// More depth passes, or turns of a thread, than anything is cut in.
        const MOST_PASSES: f64 = 10_000.0;
        let settings = Op { paths: Vec::new(), ..self.clone() };
        let Ok(written) = serde_json::to_value(settings) else { return false };
        // A number that isn't one (a division by zero's result) is written as nothing, and nothing
        // can't be read back as a number.
        if !sane(&written) || serde_json::from_value::<Op>(written).is_err() {
            return false;
        }
        // A tool under a thousandth of a millimetre across, or a point wider than flat.
        let finest = if self.tool.metric { SAME_SPOT_MM } else { SAME_SPOT_MM / 25.4 };
        if (self.tool.dia > 0.0 && self.tool.dia < finest) || !(0.0..=180.0).contains(&self.tool.angle) {
            return false;
        }
        let smallest = self.tool.dia * SMALLEST_STEP_SHARE;
        // The distance from one row or ring to the next, where the toolpath counts by it: the
        // toolpath's own, or else the tool's share of its diameter.
        let own_step = self.stepover > 0.0;
        let steps_by_it = match self.kind {
            OpKind::Pocket | OpKind::Texture | OpKind::Moulding => true,
            OpKind::Engrave => self.fill,
            OpKind::Photo => own_step,
            _ => false,
        };
        let too_fine = if own_step { self.stepover < smallest } else { self.tool.stepover < SMALLEST_TOOL_STEPOVER };
        if steps_by_it && too_fine {
            return false;
        }
        // The depth of a pass: none (zero or less) is one pass to the full depth.
        let pass = self.tool.pass_depth;
        let depth = (self.cut_depth - self.start_depth).max(self.flat_depth);
        if pass > 0.0 && (pass < smallest || depth / pass > MOST_PASSES) {
            return false;
        }
        // A thread's turns, a pitch each: none is refused where the thread is made.
        let pitch = self.thread_pitch;
        if self.kind == OpKind::Thread && pitch > 0.0 && (pitch < smallest || depth / pitch > MOST_PASSES) {
            return false;
        }
        true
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
#[path = "toolpath/cuts.rs"]
mod cuts;
#[path = "toolpath/leads.rs"]
mod leads;
#[path = "toolpath/model.rs"]
mod model;
#[path = "toolpath/ops.rs"]
mod ops;
#[path = "toolpath/order.rs"]
mod order;
#[path = "toolpath/output.rs"]
mod output;
#[path = "toolpath/pocket.rs"]
mod pocket;
#[path = "toolpath/profile.rs"]
mod profile;
#[path = "toolpath/rings.rs"]
mod rings;
#[path = "toolpath/route.rs"]
mod route;
#[path = "toolpath/vcarve.rs"]
mod vcarve;
pub use cuts::*;
use leads::*;
use model::*;
pub use ops::*;
use order::*;
pub use output::*;
pub use pocket::*;
use profile::*;
use rings::*;
pub use route::*;
pub use vcarve::*;

#[cfg(test)]
#[path = "toolpath/tests.rs"]
mod tests;
