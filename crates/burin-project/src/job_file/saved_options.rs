//! Toolpaths read from a 3D job file: their tool, their options, and whether the kept moves still follow the shapes.

use crate::{Doc, Prim, Vector};
use burin_cam::arcs::Step;
use burin_cam::toolpath::{self, default_tools, Move, Op, OpKind, Tool};
use burin_files::import::crv3d::SavedOptions;
use burin_geometry::geom::{self, Path};
use burin_model3d::relief::{self};

/// For a start corner counted along the rows of the box, top to bottom, its place going round
/// the box from the top left (place numbers, no unit).
const ROUND_THE_BOX: [u8; 8] = [0, 1, 2, 7, 3, 6, 5, 4];

/// How much further than the tool's radius, allowance and lead a saved contour may run from its
/// shapes and still count as made from them. The contours seen made from other shapes ran 60 mm
/// and more from theirs.
pub(super) const FOLLOW_SLACK: f64 = 2.0;

type Sides = Vec<([f64; 2], [f64; 2])>;

/// Whether every cutting move stays within `reach` of these shapes: false for moves made from
/// other shapes than these (a drawing changed after it was calculated).
pub fn kept_moves_follow(paths: &[Path], moves: &[Move], reach: f64) -> bool {
    // Only a cut that closes on itself, as a contour round a shape does, says which shapes it was
    // made from; an open stretch of cut can't be told apart from part of one.
    let mut closes = false;
    let mut start: Option<[f64; 3]> = None;
    for w in moves.windows(2) {
        if w[1].rapid {
            start = None;
            continue;
        }
        let s = *start.get_or_insert(w[0].p);
        if (w[1].p[0] - s[0]).hypot(w[1].p[1] - s[1]) < 0.01 && (w[1].p[0] - w[0].p[0]).hypot(w[1].p[1] - w[0].p[1]) > 0.0 {
            closes = true;
            break;
        }
    }
    if !closes {
        return true;
    }
    let cell = reach.max(1.0) * 2.0;
    let key = |q: [f64; 2]| ((q[0] / cell).floor() as i64, (q[1] / cell).floor() as i64);
    // The shapes' sides, by the squares of a grid they come near.
    let mut grid: std::collections::HashMap<(i64, i64), Sides> = std::collections::HashMap::new();
    for (a, b) in paths.iter().flat_map(|p| p.segments()) {
        let (ka, kb) = (key([a[0].min(b[0]) - reach, a[1].min(b[1]) - reach]), key([a[0].max(b[0]) + reach, a[1].max(b[1]) + reach]));
        if (kb.0 - ka.0 + 1) * (kb.1 - ka.1 + 1) > 1 << 16 {
            // Too long a side to file this way: the cut is taken as following it.
            return true;
        }
        for x in ka.0..=kb.0 {
            for y in ka.1..=kb.1 {
                grid.entry((x, y)).or_default().push((a, b));
            }
        }
    }
    let reach2 = reach * reach;
    let near = |q: [f64; 2]| grid.get(&key(q)).is_some_and(|sides| sides.iter().any(|(a, b)| geom::dist2_seg(q, *a, *b) <= reach2));
    // Every cutting move, all along it: a contour made from these shapes never strays further
    // than the tool's radius, its allowance and its lead. Places too narrow for the tool aren't
    // cut at all, so they don't count against it.
    moves.windows(2).filter(|w| !w[1].rapid).all(|w| {
        let (a, b) = ([w[0].p[0], w[0].p[1]], [w[1].p[0], w[1].p[1]]);
        let steps = ((b[0] - a[0]).hypot(b[1] - a[1]) / reach).ceil().clamp(1.0, 10_000.0) as usize;
        (0..=steps).all(|k| {
            let t = k as f64 / steps as f64;
            near([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t])
        })
    })
}

/// The tool a saved toolpath used, in a form this program knows.
pub(super) fn saved_tool(saved: &burin_files::import::crv3d::SavedToolpath) -> Tool {
    let mut tool =
        default_tools().into_iter().find(|t| t.metric && t.kind == relief::ToolKind::EndMill).unwrap_or_else(|| default_tools().remove(0));
    if let Some(t) = &saved.tool {
        // Names in those files end in a nul.
        tool.name = t.name.trim_end_matches(char::from(0)).to_string();
        tool.number = t.number;
        tool.dia = t.dia;
        tool.pass_depth = t.pass_depth;
        tool.feed = t.feed;
        tool.plunge = t.plunge;
        tool.rpm = t.rpm as f64;
        tool.stepover = if t.dia > 0.0 { (t.stepover / t.dia).clamp(0.01, 1.0) } else { tool.stepover };
        tool.clear_step = t.clear_step;
        let name = t.name.to_lowercase();
        // The kind the file writes comes first; the name only when the kind isn't one known.
        match t.kind {
            0 => {
                tool.kind = relief::ToolKind::BallNose;
                return tool;
            }
            // 1 end mill, 2 radiused end mill, 8 form tool: cut with a flat end (the corner
            // radius and the form aren't drawn yet).
            1 | 2 | 8 => return tool,
            3 if t.tip.1 > 0.0 => {
                tool.kind = relief::ToolKind::VBit;
                tool.angle = (2.0 * (t.tip.0 as f64).atan2(t.tip.1 as f64)).to_degrees();
                return tool;
            }
            // 4 engraving, 5 radiused engraving, 9 diamond drag, 10 radiused flat engraving.
            4 | 5 | 9 | 10 => {
                tool.kind = relief::ToolKind::Engraving;
                if t.tip.1 > 0.0 {
                    tool.angle = (2.0 * (t.tip.0 as f64).atan2(t.tip.1 as f64)).to_degrees();
                }
                return tool;
            }
            // 6 through drill, 7 brad-point drill.
            6 | 7 => {
                tool.kind = relief::ToolKind::Drill;
                return tool;
            }
            _ => {}
        }
        if name.contains("v-bit") || name.contains("v bit") || name.contains("grav") {
            tool.kind = relief::ToolKind::VBit;
            // Named like "V-Bit (60 deg 12 mm)" or, since Burin shows the sign, "V-Bit (60° 12 mm)".
            let spaced = name.replace('°', " deg");
            let words: Vec<&str> = spaced.split_whitespace().collect();
            tool.angle =
                words.windows(2).find(|w| w[1].starts_with("deg")).and_then(|w| w[0].trim_start_matches('(').parse().ok()).unwrap_or(90.0);
        } else if name.contains("ball") || name.contains("boule") {
            tool.kind = relief::ToolKind::BallNose;
        }
    }
    tool
}

/// The same as `fast_descents`, for the list with true arcs.
pub(super) fn fast_descent_steps(steps: &[Step], gap: f64) -> Vec<Step> {
    let mut out = Vec::with_capacity(steps.len() + 8);
    let mut at: Option<[f64; 3]> = None;
    for s in steps {
        match s {
            Step::Straight(m) => {
                if let (Some(p), false) = (at, m.rapid) {
                    let straight_down = (p[0] - m.p[0]).abs() < geom::NEAR && (p[1] - m.p[1]).abs() < geom::NEAR && m.p[2] < p[2];
                    if straight_down && p[2] > gap && m.p[2] < gap {
                        out.push(Step::Straight(Move { p: [m.p[0], m.p[1], gap], rapid: true, join: false }));
                    }
                }
                at = Some(m.p);
            }
            Step::Arc { end, .. } => at = Some(*end),
        }
        out.push(*s);
    }
    out
}

/// Takes a saved group's shapes off the sheet and makes the group of them. With only one shape
/// found there's nothing to group.
pub(super) fn saved_group(
    doc: &mut Doc,
    by_mark: &std::collections::HashMap<[u8; 16], u64>,
    group: &burin_files::import::crv3d::SavedGroup,
) -> Option<Vector> {
    let mut members = Vec::new();
    for item in &group.items {
        match item {
            burin_files::import::crv3d::SavedItem::Shape(mark) => {
                let at = by_mark.get(mark).and_then(|id| doc.vectors.iter().position(|v| v.id() == *id));
                members.extend(at.map(|at| doc.vectors.remove(at)));
            }
            burin_files::import::crv3d::SavedItem::Group(inner) => members.extend(saved_group(doc, by_mark, inner)),
        }
    }
    if members.len() < 2 {
        return members.pop();
    }
    let layer = group.layer.unwrap_or(members[0].layer);
    let paths = members.iter().flat_map(|m| m.paths.iter().cloned()).collect();
    Some({
        let mut v = Vector::new(doc.new_id(), paths, Prim::Free).placed(layer, 0, 0);
        v.members = members;
        v
    })
}

/// Sets a toolpath up the way the file says, so that working it out again gives the same cut.
pub(super) fn saved_options(op: &mut Op, o: &SavedOptions) {
    set_cut_style_and_tabs(op, o);
    set_ramp(op, o);
    set_leads(op, o);
    set_last_pass(op, o);
    set_start_point(op, o);
    set_order(op, o);
    set_raster_and_drill(op, o);
}

/// Sets the cut direction, the tabs, the corners and the stepdown the file says.
fn set_cut_style_and_tabs(op: &mut Op, o: &SavedOptions) {
    op.climb = o.climb.unwrap_or(op.climb);
    op.tabs = o.tabs;
    op.zigzag_open = o.zigzag_open;
    op.tab_length = o.tab_length.unwrap_or(op.tab_length);
    op.tab_thickness = o.tab_thickness.unwrap_or(op.tab_thickness);
    op.tab_count = o.tab_count.unwrap_or(op.tab_count);
    // Spread as the file has them, where the saved moves put them.
    op.tabs_off_corners = false;
    op.fewer_lifts = false;
    op.moulding_auto = false;
    op.chamfer_direction = false;
    op.sharp_corners = o.sharp_corners;
    op.flat_depth = o.flat_depth.unwrap_or(op.flat_depth);
    op.keep_exact = o.keep_exact;
}

/// Sets how the tool ramps into the material.
fn set_ramp(op: &mut Op, o: &SavedOptions) {
    op.ramp = o.ramp;
    op.ramp_kind = match o.ramp_kind {
        Some(1) => toolpath::RampKind::ZigZag,
        Some(2) => toolpath::RampKind::Spiral,
        _ => toolpath::RampKind::Smooth,
    };
    op.ramp_angle_limit = o.ramp_angle_limit.unwrap_or(op.ramp_angle_limit);
    op.ramp_distance = o.ramp_distance.unwrap_or(op.ramp_distance);
    op.ramp_by_angle = o.ramp_by_angle;
    op.ramp_angle = o.ramp_angle.unwrap_or(op.ramp_angle);
    op.ramp_on_lead = o.ramp_on_lead;
}

/// Sets the lead-in and lead-out and the overcut.
fn set_leads(op: &mut Op, o: &SavedOptions) {
    op.lead = o.lead;
    op.lead_circular = o.lead_circular;
    op.lead_distance = o.lead_length.unwrap_or(op.lead_distance);
    op.lead_angle = o.lead_angle.unwrap_or(op.lead_angle);
    op.lead_radius = o.lead_radius.unwrap_or(op.lead_radius);
    op.lead_out = o.lead_out;
    op.overcut = o.overcut.unwrap_or(op.overcut);
}

/// Sets the last pass and the thickness left for it.
fn set_last_pass(op: &mut Op, o: &SavedOptions) {
    op.last_pass = o.last_pass;
    op.last_allowance = o.last_allowance.unwrap_or(op.last_allowance);
    op.last_reverse = o.last_reverse;
    op.last_thickness = o.last_thickness.unwrap_or(0.0);
}

/// Sets where the cut starts, kept or nearest a point of the shape's box.
fn set_start_point(op: &mut Op, o: &SavedOptions) {
    if o.keep_starts {
        op.start_at = toolpath::StartAt::Keep;
    } else if let Some(place) = o.nearest_start {
        // The file counts along the rows, top to bottom; the form goes round the box from the top left.
        if let Some(spot) = ROUND_THE_BOX.get(place as usize) {
            op.start_at = toolpath::StartAt::Near(*spot);
        }
    }
}

/// Sets the order the shapes are cut in.
fn set_order(op: &mut Op, o: &SavedOptions) {
    if o.sequence.is_empty() && !o.selection_order {
        return;
    }
    let has = |code: u32| o.sequence.contains(&code);
    let selection = o.selection_order || has(10);
    let choices = toolpath::OrderChoices { selection, left_to_right: has(0), bottom_to_top: has(2), grid: has(6), shortest: has(8) };
    if op.order_choices.is_some() {
        op.order_choices = Some(choices);
    }
    op.order = if selection { toolpath::Order::AsDrawn } else { toolpath::Order::Nearest };
}

/// Sets the raster rows, the outline pass and the peck drilling.
fn set_raster_and_drill(op: &mut Op, o: &SavedOptions) {
    op.peck = o.peck;
    op.retract_gap = o.retract_gap.unwrap_or(op.retract_gap);
    op.raster = o.raster;
    op.raster_angle = o.raster_angle.unwrap_or(op.raster_angle);
    op.raster_allowance = o.raster_allowance.unwrap_or(op.raster_allowance);
    op.raster_second = o.raster_second;
    op.profile_pass = match o.profile_pass {
        Some(1) => toolpath::ProfilePass::First,
        Some(2) => toolpath::ProfilePass::Last,
        Some(0) => toolpath::ProfilePass::None,
        _ => op.profile_pass,
    };
}

pub(super) fn saved_kind(kind: &str) -> OpKind {
    let kind = kind.to_lowercase();
    if kind.contains("drill") {
        OpKind::Drill
    } else if kind.contains("pocket") || kind.contains("areaclear") {
        OpKind::Pocket
    } else if kind.contains("carve") {
        OpKind::VCarve
    } else if kind.contains("engrav") {
        OpKind::Engrave
    } else {
        OpKind::Profile
    }
}

/// A file keeps each plunge as one move from the travel height. The tool in fact comes down
/// fast to just above the material first, which saves a long slow descent through the air.
pub(super) fn fast_descents(moves: &[([f64; 3], bool)], gap: f64) -> Vec<([f64; 3], bool)> {
    let mut out = Vec::with_capacity(moves.len() + 8);
    let mut at: Option<[f64; 3]> = None;
    for (q, rapid) in moves {
        if let (Some(p), false) = (at, *rapid) {
            let straight_down = (p[0] - q[0]).abs() < geom::NEAR && (p[1] - q[1]).abs() < geom::NEAR && q[2] < p[2];
            if straight_down && p[2] > gap && q[2] < gap {
                out.push(([q[0], q[1], gap], true));
            }
        }
        out.push((*q, *rapid));
        at = Some(*q);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use burin_cam::toolpath::{blank_op, Order, OrderChoices, ProfilePass, RampKind, StartAt};

    /// A profile whose every setting a saved file could touch is away from its blank value.
    fn busy_op() -> Op {
        let mut op = blank_op(OpKind::Profile, "Part".into(), default_tools()[0].clone(), 0.1, Vec::new());
        (op.climb, op.tabs, op.tab_length, op.tab_thickness, op.tab_count) = (true, true, 7.0, 1.5, 6);
        (op.ramp, op.ramp_distance, op.ramp_angle, op.ramp_angle_limit, op.ramp_kind) = (true, 9.0, 11.0, 13.0, RampKind::Spiral);
        (op.lead, op.lead_distance, op.lead_angle, op.lead_radius, op.overcut) = (true, 2.5, 33.0, 1.25, 0.4);
        (op.last_pass, op.last_allowance, op.last_reverse, op.flat_depth) = (true, 0.3, true, 0.8);
        (op.raster_angle, op.raster_allowance, op.retract_gap, op.last_thickness) = (15.0, 0.6, 2.2, 0.2);
        op.profile_pass = ProfilePass::First;
        op.start_at = StartAt::Near(5);
        op.order = Order::LeftToRight;
        op
    }

    #[test]
    fn what_the_file_leaves_out_keeps_its_value_and_what_it_only_ticks_is_cleared() {
        let mut op = busy_op();
        let mut expected = busy_op();
        saved_options(&mut op, &SavedOptions::default());
        // Ticks are taken as the file has them; the sizes the file leaves out stay as they were.
        (expected.tabs, expected.ramp, expected.lead, expected.last_pass, expected.last_reverse) = (false, false, false, false, false);
        // The spreading of tabs, lifts and mouldings is left as the file has it.
        (expected.tabs_off_corners, expected.fewer_lifts, expected.moulding_auto, expected.chamfer_direction) =
            (false, false, false, false);
        expected.last_thickness = 0.0;
        expected.ramp_kind = RampKind::Smooth;
        assert_eq!(format!("{op:?}"), format!("{expected:?}"));
    }

    #[test]
    fn what_the_file_says_is_set() {
        let mut op = busy_op();
        let o = SavedOptions {
            climb: Some(false),
            tabs: true,
            tab_length: Some(4.0),
            tab_thickness: Some(0.5),
            tab_count: Some(3),
            ramp: true,
            ramp_kind: Some(1),
            ramp_distance: Some(20.0),
            ramp_angle: Some(5.0),
            ramp_angle_limit: Some(50.0),
            lead_length: Some(6.0),
            lead_angle: Some(45.0),
            lead_radius: Some(2.0),
            overcut: Some(0.1),
            last_allowance: Some(0.05),
            flat_depth: Some(1.0),
            raster_angle: Some(30.0),
            raster_allowance: Some(0.2),
            retract_gap: Some(1.0),
            last_thickness: Some(0.4),
            profile_pass: Some(2),
            nearest_start: Some(3),
            sequence: vec![0, 8],
            ..Default::default()
        };
        saved_options(&mut op, &o);
        assert_eq!((op.climb, op.tabs, op.tab_length, op.tab_thickness, op.tab_count), (false, true, 4.0, 0.5, 3));
        assert_eq!((op.ramp_kind, op.ramp_distance, op.ramp_angle, op.ramp_angle_limit), (RampKind::ZigZag, 20.0, 5.0, 50.0));
        assert_eq!((op.lead_distance, op.lead_angle, op.lead_radius, op.overcut), (6.0, 45.0, 2.0, 0.1));
        assert_eq!((op.last_allowance, op.flat_depth, op.raster_angle, op.raster_allowance), (0.05, 1.0, 30.0, 0.2));
        assert_eq!((op.retract_gap, op.last_thickness, op.profile_pass), (1.0, 0.4, ProfilePass::Last));
        assert_eq!(op.start_at, StartAt::Near(7), "place 3 of the file's rows is 7 going round the box");
        assert_eq!(op.order, Order::Nearest);
        assert_eq!(
            op.order_choices,
            Some(OrderChoices { selection: false, left_to_right: true, bottom_to_top: false, grid: false, shortest: true })
        );
    }
}
