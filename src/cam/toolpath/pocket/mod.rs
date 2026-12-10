//! Pockets: offset rings, raster rows, adaptive clearing, and what is left after them.

use super::*;
use helix::helix_down;
use leftovers::leftovers_after;
use rings::Rings;
use spots::{cut_spots, tuck_spots};
use types::Pass;

pub(super) use adaptive::adaptive_paths;
pub(super) use grid::squared_distances;
pub(super) use helix::adaptive_helix;
pub(super) use leftovers::leftovers;
pub(super) use middle_line::{encloses_higher, middle_line_of, onto_middle_line};
pub(super) use rings::RING_LINK_STEPS;
pub(super) use rows::{cut_rows, pocket_rows, row_spans, scan_rows};

mod adaptive;
mod edge;
mod grid;
mod helix;
mod leftovers;
mod middle_line;
mod rings;
mod rows;
mod spots;
mod stock;
mod types;
mod walls;

/// How much short of the distance from the walls raster rows may go, in cells of the pocket's distance
/// grid: half a cell (0.025 mm for a 3.175 mm tool), which matches saved jobs' rows and lifts.
const RASTER_TOLERANCE_CELLS: f64 = 0.5;

/// How much of the toolpath's tolerance a cut of an adaptive pocket may come nearer a wall than
/// asked. Burin's choice: the pass round the wall keeps about as close.
pub(super) const ADAPTIVE_WALL_SHARE: f64 = 0.5;

/// How far from a pass, in stepovers, a spot it missed may be for the pass to reach out to it on
/// the way round. Burin's choice.
const SPOT_DETOUR_STEPS: f64 = 2.0;

pub(super) fn step_of(op: &Op) -> f64 {
    if op.stepover > 0.0 {
        op.stepover
    } else {
        (op.tool.dia * op.tool.stepover).max(1e-4)
    }
}

/// Clears each separate pocket in turn, every one on a grid fitting just that pocket.
pub(super) fn pocket(e: &mut Emit, op: &Op) {
    // A pocket's rings grow from its walls and around its islands until they meet, so shapes one
    // inside the other stay together, however far apart.
    let mut sets = regions(&op.paths, 2.0 * op.tool.dia, true);
    if let Some(choices) = op.order_choices {
        let shapes: Vec<(Vec<P>, bool)> = sets.iter().map(|set| (op.paths[set[0]].pts.clone(), true)).collect();
        let mut ordered: Vec<Vec<usize>> = Vec::with_capacity(sets.len());
        for i in sequence_order(&shapes, wanted_order(op, choices), e.last()) {
            ordered.push(std::mem::take(&mut sets[i]));
        }
        sets = ordered;
    } else {
        let at = e.last();
        let far = |set: &Vec<usize>| {
            let shapes: Vec<&Path> = set.iter().map(|i| &op.paths[*i]).collect();
            bbox(shapes).map_or(f64::MAX, |(lo, hi)| ((lo[0] + hi[0]) / 2.0 - at[0]).hypot((lo[1] + hi[1]) / 2.0 - at[1]))
        };
        if op.order != Order::AsDrawn {
            sets.sort_by(|a, b| far(a).total_cmp(&far(b)));
        }
    }
    for set in sets {
        let mut one = op.clone();
        one.paths = set.iter().map(|i| op.paths[*i].clone()).collect();
        pocket_set(e, &one);
    }
}

fn pocket_set(e: &mut Emit, op: &Op) {
    let radius = op.tool.dia / 2.0 + op.allowance;
    let step = step_of(op);
    let Some(field) = Field::build_to(&op.paths, op.tool.dia, 900, op.tool.dia / 64.0) else { return };
    let exact_loops: Option<Vec<Vec<P>>> = op.paths.iter().all(|p| p.closed).then(|| op.paths.iter().map(|p| p.pts.clone()).collect());
    let exact = exact_loops.as_deref();
    let zs = depths(op);
    // Places only just as wide as the tool, a hole of its own diameter say, where the first ring
    // shrinks to nothing: they are still cut (the widest
    // point is tested against the radius less the tolerance).
    let snug = if op.rest_only { Vec::new() } else { snug_spots(&field, &op.paths, radius, toolpath_tolerance(op)) };
    // The field was built, so there are closed shapes and a box round them.
    let (lo, hi) = bbox(&op.paths).unwrap();
    let rings = Rings { op, field: &field, step, radius, exact };
    let mut previous = -op.start_depth;
    let cut_from = e.moves.len();
    let mut spots: Option<Vec<P>> = None;
    let mut adaptive: Option<Vec<(Vec<P>, bool)>> = None;
    // With ramping on, where an adaptive pocket's first cut comes down and how wide a helix fits there.
    let entry = (op.adaptive && op.ramp && !op.rest_only).then(|| adaptive_helix(&field, &op.paths, op.tool.dia / 2.0, radius));
    for z in &zs {
        let depth_from = e.moves.len();
        if op.rest_only {
            rings.ring(e, radius, Pass { z: *z, from: previous });
            // Then what the larger tool couldn't reach: corners and slots too narrow for it.
            // Both tools are worked out in one go.
            if let Some(big) = &op.last_clearance() {
                let big_r = big.dia / 2.0;
                let rest = spots.get_or_insert_with(|| {
                    leftovers_after(
                        &field,
                        op.tool.dia / 2.0,
                        radius,
                        op.allowance,
                        &e.moves[cut_from..],
                        Some((big_r, big_r + op.allowance)),
                    )
                });
                e.retract();
                cut_spots(e, rest, *z, &field, radius);
            }
        } else if op.adaptive {
            let helix = entry.map_or(0.0, |(_, r)| r);
            // A cut may come nearer a wall than asked by half the tolerance, as the pass round the wall does.
            let walls = (op.paths.as_slice(), toolpath_tolerance(op) * ADAPTIVE_WALL_SHARE);
            let paths = adaptive.get_or_insert_with(|| adaptive_paths(&field, walls, op.tool.dia / 2.0, radius, step, op.climb, entry));
            for (k, (pts, stay_down)) in paths.iter().enumerate() {
                let Some(first) = pts.first() else { continue };
                if k == 0 && helix > field.cell {
                    // The first cut then comes down in that helix rather than straight.
                    helix_down(e, op, *first, helix, previous, *z);
                } else if *stay_down && k > 0 && (e.last()[2] - *z).abs() < crate::geom::SAME {
                    e.join(first[0], first[1], *z);
                } else {
                    e.go_to(first[0], first[1], *z);
                }
                for p in &pts[1..] {
                    e.feed(p[0], p[1], *z);
                }
            }
            // A last pass round the wall leaves it clean.
            rings.ring(e, radius, Pass { z: *z, from: *z });
        } else if op.raster {
            if op.profile_pass == ProfilePass::First {
                rings.ring(e, radius, Pass { z: *z, from: previous });
            }
            // An outline pass cleans up after the rows, so they can stop short of it.
            let extra = if op.profile_pass == ProfilePass::None { 0.0 } else { op.raster_allowance.abs() };
            let clear = radius + extra;
            // The rows' box is this pocket's own outline offset by that much, checked against saved jobs pocket by pocket.
            // Exact offsets when every shape is closed, as for the rings: the rows then end right
            // on the outline they are clipped to.
            let offset: Vec<Path> = if exact.is_some() {
                area_contours(&field, clear, toolpath_tolerance(op), exact).into_iter().map(Path::closed).collect()
            } else {
                field.contours(clear).into_iter().map(Path::closed).collect()
            };
            let rows_exact = exact.is_some();
            let (box_lo, box_hi) = bbox(&offset).unwrap_or(([lo[0] + clear, lo[1] + clear], [hi[0] - clear, hi[1] - clear]));
            let rows = pocket_rows(box_lo, box_hi, op.raster_angle, step);
            // Rows may come short of the full distance by a hair, as the offset is made by the distance
            // less its tolerance: a row that just touches the edge is still cut, as in saved jobs.
            let reach = clear - field.cell * RASTER_TOLERANCE_CELLS;
            let edges: Vec<Vec<P>> = offset.iter().map(|p| p.pts.clone()).collect();
            let ramp = (op.ramp && op.ramp_distance > 0.0).then_some((previous, op.ramp_distance));
            cut_rows(e, rows, field.cell, *z, &edges, &|x, y| field.sample(x, y) >= reach, rows_exact, ramp);
            // A second set of rows across the first, in the same box, added after them (the rows at
            // the angle + 90 degrees join the first set).
            if op.raster_second {
                let across = pocket_rows(box_lo, box_hi, op.raster_angle + 90.0, step);
                cut_rows(e, across, field.cell, *z, &edges, &|x, y| field.sample(x, y) >= reach, rows_exact, ramp);
            }
            if op.profile_pass == ProfilePass::Last {
                rings.ring(e, radius, Pass { z: *z, from: *z });
            }
        } else {
            // Clear from the middle outward, so the last ring cleans the wall.
            let mut levels = Vec::new();
            let mut level = radius;
            while !field.contours(level).is_empty() {
                levels.push(level);
                level += step;
            }
            rings.ring_tree(e, &levels, Pass { z: *z, from: previous });
        }
        // There, a circle of a hundredth of the tool's radius, as the saved test job has (a 3 mm
        // hole with a 3 mm end mill: a circle 0.015 mm round its middle). Its size is estimated
        // from that one job; it is only a plunge with a hair of movement.
        for c in &snug {
            let r = op.tool.dia / 2.0 * SNUG_CIRCLE_SHARE;
            e.go_to(c[0] + r, c[1], *z);
            for k in 1..=16 {
                let a = std::f64::consts::TAU * k as f64 / 16.0 * if op.climb { 1.0 } else { -1.0 };
                e.feed(c[0] + r * a.cos(), c[1] + r * a.sin(), *z);
            }
        }
        // What the passes above didn't reach, worked out once and cut at every depth, going on from
        // the passes without lifting. A pocket that only clears the rest of a larger tool leaves the
        // other tool's share on purpose.
        if !op.rest_only {
            let spots = spots.get_or_insert_with(|| leftovers(&field, op.tool.dia / 2.0, radius, op.allowance, &e.moves[cut_from..]));
            let missed = tuck_spots(e, spots, depth_from, *z, &field, radius, SPOT_DETOUR_STEPS * step);
            cut_spots(e, &missed, *z, &field, radius);
        }
        // Staying down for the next depth, the tool waits here: what comes next lifts if it must.
        let last_depth = zs.last().is_none_or(|l| (l - z).abs() < crate::geom::NIL);
        if !op.fewer_lifts || op.rest_only || last_depth {
            e.retract();
        }
        previous = *z;
    }
}

/// What's ticked, or only the order of selection when that's what the form asks for.
pub(super) fn wanted_order(op: &Op, choices: OrderChoices) -> OrderChoices {
    if op.order == Order::AsDrawn && !choices.selection {
        return OrderChoices { selection: true, left_to_right: false, bottom_to_top: false, grid: false, shortest: false };
    }
    choices
}
