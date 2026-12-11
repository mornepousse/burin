//! The toolpaths of a job file: their settings, and the moves and arcs they were saved with.

use super::saved_options::{fast_descent_steps, fast_descents, kept_moves_follow, saved_kind, saved_options, saved_tool, FOLLOW_SLACK};
use super::ShapesRead;
use crate::cam::arcs::Step;
use crate::cam::toolpath::{self, Move, Op, OpKind};
use crate::files::import::crv3d::{Project, SavedToolpath};
use crate::geometry::geom::{self, Path};
use crate::project::{Doc, Toolpath};
use std::collections::HashSet;
use std::sync::Arc;

/// Where a point of the job file goes on the job.
struct Placing {
    /// Everything here counts from the sheet's bottom left corner.
    shift: [f64; 2],
    /// Heights in the file count from where its Z zero is; here they count from the top.
    down: f64,
}

impl Placing {
    fn place(&self, q: [f64; 3]) -> [f64; 3] {
        // The file holds these at single precision: more decimals would only be noise.
        let tidy = |v: f64| (v * 10_000.0).round() / 10_000.0;
        [tidy(q[0] + self.shift[0]), tidy(q[1] + self.shift[1]), tidy(q[2] - self.down)]
    }
}

/// The file's toolpaths, with the moves and arcs they were saved with.
pub(super) fn saved_toolpaths(doc: &mut Doc, p: &Project, shift: [f64; 2], shapes: &ShapesRead) {
    // Heights in the file count from where its Z zero is; here they count from the top.
    let down = if doc.job.z_on_bed { doc.job.thickness } else { 0.0 };
    let placing = Placing { shift, down };
    let palette = [[80, 150, 230], [230, 120, 70], [90, 190, 120], [200, 110, 200], [220, 190, 70], [90, 190, 200]];
    for (k, saved) in p.toolpaths.iter().enumerate() {
        if k == 0 {
            saved_heights(doc, saved, &placing);
        }
        let mut op = saved_op(doc, saved, shapes);
        let moves = placed_moves(saved, &placing);
        // A contour saved before its drawing changed: its moves cut shapes that aren't these.
        // Such moves are kept as they are, but with no shapes of
        // their own, so the toolpath shows as needing Recalculate.
        if saved.kind.starts_with("Profile")
            && !op.source.is_empty()
            && !kept_moves_follow(
                &op.paths,
                &moves,
                op.tool.dia / 2.0 + op.allowance.abs() + if op.lead { op.lead_length() } else { 0.0 }.max(op.overcut) + FOLLOW_SLACK,
            )
        {
            op.paths = Vec::new();
        }
        let moves = Arc::new(moves);
        let steps = placed_steps(saved, &placing);
        doc.toolpaths.push(Toolpath {
            group: None,
            op,
            visible: true,
            kept_moves: Some(moves.clone()),
            kept_steps: Some(Arc::new(steps)),
            moves,
            color: palette[k % palette.len()],
            face: doc.active_face,
            sheet: doc.active_sheet,
        });
    }
}

/// The heights fast moves travel at and the start point, as the first toolpath has them.
fn saved_heights(doc: &mut Doc, saved: &SavedToolpath, placing: &Placing) {
    let down = placing.down;
    // Kept from the zero, as the file's own moves are in the job's coordinates.
    let (home, zero) = (placing.place(saved.home), doc.job.origin());
    doc.machine = doc.machine.with_safe_z(saved.safe_z - down).with_plunge_gap(saved.plunge_gap - down).with_home([
        home[0] - zero[0],
        home[1] - zero[1],
        home[2],
    ]);
}

/// A toolpath's settings: its tool, the shapes it follows, its depths and options.
fn saved_op(doc: &Doc, saved: &SavedToolpath, shapes: &ShapesRead) -> Op {
    let tool = saved_tool(saved);
    let op_kind = saved_kind(&saved.kind);
    let sources: Vec<u64> = saved.sources.iter().filter_map(|m| shapes.by_mark.get(m).copied()).collect();
    let paths: Vec<Path> =
        sources.iter().filter_map(|id| doc.vectors.iter().find(|v| v.id == *id)).flat_map(|v| v.paths.iter().cloned()).collect();
    // The file counts its cut depth and passes from the start depth; here they count from the top.
    let mut op = toolpath::blank_op(op_kind, saved.name.clone(), tool, saved.start_depth + saved.cut_depth, paths);
    op.start_depth = saved.start_depth;
    op.passes = saved.passes.iter().map(|d| d + saved.start_depth).collect();
    op.allowance = saved.allowance;
    op.dwell = saved.dwell;
    op.notes = saved.notes.clone();
    // Only a toolpath that can be made again the same way follows its shapes. Others keep
    // their moves as saved: V-carves, and those made partly from shapes since removed.
    let can_follow = (saved.kind.starts_with("Profile") || saved.kind == "Pocket" || saved.kind == "Drill")
        && !saved.options.area_clear
        && !saved.options.special;
    let whole = !sources.is_empty() && sources.len() == saved.sources.len();
    op.tab_spots = sources.iter().filter_map(|id| shapes.tabs_of.get(id)).flatten().copied().collect();
    op.source = if can_follow && whole { sources } else { Vec::new() };
    saved_options(&mut op, &saved.options);
    if saved.kind.ends_with("Inside") {
        op.side = toolpath::Side::Inside;
    } else if saved.kind.ends_with("On") {
        op.side = toolpath::Side::On;
    }
    op
}

/// The straight moves the file marks as joins, by where each starts and ends.
fn saved_joins(steps: &[Step]) -> HashSet<([u64; 3], [u64; 3])> {
    // Joins are marked on the file's own straight moves; the same start and end mark them here.
    let mut joins: HashSet<([u64; 3], [u64; 3])> = HashSet::new();
    let mut was: Option<[f64; 3]> = None;
    for step in steps {
        let end = match step {
            Step::Straight(m) => {
                if let (true, Some(from)) = (m.join, was) {
                    joins.insert((from.map(f64::to_bits), m.p.map(f64::to_bits)));
                }
                m.p
            }
            Step::Arc { end, .. } => *end,
        };
        was = Some(end);
    }
    joins
}

/// A toolpath's moves as saved, put on the job.
fn placed_moves(saved: &SavedToolpath, placing: &Placing) -> Vec<Move> {
    let joins = saved_joins(&saved.steps);
    let descents = fast_descents(&saved.moves, saved.plunge_gap);
    descents
        .iter()
        .enumerate()
        .map(|(i, &(q, rapid))| {
            let join = !rapid && i > 0 && joins.contains(&(descents[i - 1].0.map(f64::to_bits), q.map(f64::to_bits)));
            Move { p: placing.place(q), rapid, join }
        })
        .collect()
}

/// A toolpath's lines and arcs as saved, put on the job.
fn placed_steps(saved: &SavedToolpath, placing: &Placing) -> Vec<Step> {
    fast_descent_steps(&saved.steps, saved.plunge_gap)
        .into_iter()
        .map(|s| match s {
            Step::Straight(m) => Step::Straight(Move { p: placing.place(m.p), rapid: m.rapid, join: m.join }),
            Step::Arc { end, centre, counter_clockwise } => {
                let c = placing.place([centre[0], centre[1], 0.0]);
                Step::Arc { end: placing.place(end), centre: [c[0], c[1]], counter_clockwise }
            }
        })
        .collect()
}

/// Gives each V-Carve its clearing tool back.
pub(super) fn pair_carvings_with_clearing(doc: &mut Doc, p: &Project) {
    // A V-Carve made with a clearing tool is saved as two toolpaths of one calculation: its own
    // ("VCarveToolpath") and the clearing tool's ("AreaClearToolpath"), which are paired
    // again by the identifier they share when the V-Carve is edited. That
    // identifier isn't read here, so the pair is found by name: the clearing toolpath of the same
    // name. The V-Carve gets its clearing tool back, so a recalculation cuts the same rings.
    let base = doc.toolpaths.len() - p.toolpaths.len();
    for (k, saved) in p.toolpaths.iter().enumerate() {
        if !saved.kind.to_lowercase().contains("carve") {
            continue;
        }
        let partner =
            p.toolpaths.iter().enumerate().find(|(j, o)| *j != k && o.name == saved.name && o.kind.to_lowercase().contains("areaclear"));
        if let Some((j, _)) = partner {
            let tool = doc.toolpaths[base + j].op.tool.clone();
            let op = &mut doc.toolpaths[base + k].op;
            if op.clearance_tool.is_none() {
                op.clearance_tool = Some(tool);
            }
            // The clearing toolpath clears the flat, which starts where the V reaches the flat
            // depth: as when Burin makes the pair, its pocket keeps that far off the shapes
            // (the plates' clearing rings lie 1.0 + the tool's radius in, a 90° V-bit at a 1 mm
            // flat).
            let (flat, half, carve_allowance) = (op.flat_depth, (op.tool.angle.to_radians() / 2.0).tan(), op.allowance);
            if flat > 0.0 && op.tool.angle >= toolpath::FLAT_TOOL_ANGLE {
                let clear = &mut doc.toolpaths[base + j].op;
                if clear.kind == OpKind::Pocket && clear.allowance.abs() < geom::SAME {
                    clear.allowance = flat * half + carve_allowance;
                }
            }
        }
    }
}
