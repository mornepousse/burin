//! A toolpath's settings: everything the form asks, as it is saved in the project.

use super::*;

mod blank;
mod sanity;
mod units;

pub use blank::blank_op;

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
    /// A pocket's rings are evenly apart, a little closer than the stepover, so that the last one
    /// falls on the middle of its widest part.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub even_rings: bool,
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
    /// The tabs are only those put on the drawing (`tab_spots`), none until one is put, rather
    /// than `tab_count` spread by Burin.
    #[serde(default)]
    pub tabs_by_hand: bool,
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

impl Op {
    /// The clearing tools in the order they cut: the first one, then the smaller ones that are
    /// still bigger than the toolpath's own tool, largest first. Each clears where the one before
    /// it couldn't reach.
    pub fn clearing_chain(&self) -> Vec<Tool> {
        let Some(first) = &self.clearance_tool else { return Vec::new() };
        let mut more: Vec<&Tool> = self
            .more_clearance
            .iter()
            .filter(|t| t.dia < first.dia - burin_geometry::geom::SAME && t.dia > self.tool.dia + burin_geometry::geom::SAME)
            .collect();
        more.sort_by(|a, b| b.dia.total_cmp(&a.dia));
        more.dedup_by(|a, b| (a.dia - b.dia).abs() < burin_geometry::geom::SAME);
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

pub(super) fn one() -> usize {
    1
}

fn default_lead_sweep() -> f64 {
    90.0
}

fn default_lead_angle() -> f64 {
    90.0
}
