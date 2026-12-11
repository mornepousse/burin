//! A toolpath's settings: everything the form asks, as it is saved in the project.

use super::*;

/// The least stepover the interface gives a tool, as a share of its diameter (less a
/// little for rounding): a tool with less was not made here.
const SMALLEST_TOOL_STEPOVER: f64 = 0.005 - 1e-9;
/// A stepover, pass depth or pitch typed for one toolpath can be finer, but under this
/// share of the tool's diameter it is no step: counting by it would never end.
const SMALLEST_STEP_SHARE: f64 = 0.001;
/// More depth passes, or turns of a thread, than anything is cut in.
const MOST_PASSES: f64 = 10_000.0;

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
            even_rings: _,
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
            f.change_units(k);
        }
        if let Some(p) = photo {
            photo_change_units(p, k);
        }
    }

    /// Whether its sizes, depths and speeds are numbers something could be cut with. A damaged
    /// file can hold any.
    pub(super) fn sane_settings(&self) -> bool {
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
        even_rings: false,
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

pub(super) fn sane(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::Number(n) => !n.is_f64() || n.as_f64().is_some_and(|x| x.abs() <= 1e9),
        serde_json::Value::Array(list) => list.iter().all(sane),
        serde_json::Value::Object(fields) => fields.values().all(sane),
        _ => true,
    }
}

/// Puts the lengths of a picture to carve in the other unit, as `Op::change_units` does.
fn photo_change_units(p: &mut crate::photo::PhotoSource, k: f64) {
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
