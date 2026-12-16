//! Pockets: offset rings, raster rows, adaptive clearing, and what is left after them.

use super::*;
use adaptive::adaptive_pass;
use clearance::Clearance;
use leftovers::leftovers_after;
use rings::Rings;
use rows::raster_pass;
use spots::{cut_spots, tuck_spots};
use types::{Pass, Tree};

pub(super) use grid::squared_distances;
pub(super) use helix::adaptive_helix;
pub(super) use leftovers::leftovers;
pub(super) use middle_line::{encloses_higher, middle_line_of, onto_middle_line};
pub(super) use rings::RING_LINK_STEPS;
pub(super) use rows::{cut_rows, row_spans, scan_rows};
// The engine's tests work these out on their own; the engine itself only asks for a pocket.
#[cfg(test)]
pub(super) use adaptive::{adaptive_paths, ADAPTIVE_WALL_SHARE};
#[cfg(test)]
pub(super) use rows::pocket_rows;

mod adaptive;
mod clearance;
mod covered;
mod edge;
mod grid;
mod helix;
mod leftovers;
mod middle_line;
mod one_way;
mod parents;
mod rings;
mod rows;
mod spots;
mod stock;
mod types;
mod walls;

/// How far from a pass, in stepovers, a spot it missed may be for the pass to reach out to it on
/// the way round. Burin's choice.
const SPOT_DETOUR_STEPS: f64 = 2.0;

/// How far past a whole number of rings, in stepovers, a pocket may be and not get one more.
const SAME_NUMBER_OF_RINGS: f64 = 0.01;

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
    let Some((lo, hi)) = bbox(&op.paths) else { return };
    let rings = Rings { op, field: &field, step, radius, exact };
    let mut previous = -op.start_depth;
    let cut_from = e.moves.len();
    let mut spots: Option<Vec<P>> = None;
    let mut adaptive: Option<Vec<(Vec<P>, bool)>> = None;
    // The rings, the same at every depth, made at the first.
    let mut tree: Option<Option<Tree>> = None;
    // With ramping on, where an adaptive pocket's first cut comes down and how wide a helix fits there.
    let entry = (op.adaptive && op.ramp && !op.rest_only).then(|| adaptive_helix(&field, &op.paths, op.tool.dia / 2.0, radius));
    for z in &zs {
        let depth_from = e.moves.len();
        let pass = Pass { z: *z, from: previous };
        if op.rest_only {
            rest_pass(e, &rings, pass, cut_from, &mut spots);
        } else if op.adaptive {
            adaptive_pass(e, &rings, pass, entry, &mut adaptive);
        } else if op.raster {
            raster_pass(e, &rings, pass, (lo, hi));
        } else {
            // Clear from the middle outward, so the last ring cleans the wall.
            let tree = tree.get_or_insert_with(|| {
                let levels = if op.even_rings { even_levels(&field, radius, step) } else { ring_levels(&field, radius, step) };
                rings.ring_tree(&levels)
            });
            if let Some(tree) = tree {
                rings.cut_tree(e, tree, pass);
            }
        }
        snug_circles(e, op, &snug, *z);
        // What the passes above didn't reach, worked out once and cut at every depth, going on from
        // the passes without lifting. A pocket that only clears the rest of a larger tool leaves the
        // other tool's share on purpose.
        if !op.rest_only {
            let spots = spots.get_or_insert_with(|| leftovers(&field, op.tool.dia / 2.0, radius, op.allowance, &e.moves[cut_from..]));
            let room = Clearance::new(&field, radius, toolpath_tolerance(op));
            let missed = tuck_spots(e, spots, depth_from, *z, &room, SPOT_DETOUR_STEPS * step);
            cut_spots(e, &missed, *z, &room);
        }
        // Staying down for the next depth, the tool waits here: what comes next lifts if it must.
        let last_depth = zs.last().is_none_or(|l| (l - z).abs() < burin_geometry::geom::NIL);
        if !op.fewer_lifts || op.rest_only || last_depth {
            e.retract();
        }
        previous = *z;
    }
}

/// One depth of a pocket that only clears what a larger tool left: the pass round the wall, then
/// the spots that tool couldn't reach, found once (`spots`) from the moves since `cut_from`.
fn rest_pass(e: &mut Emit, rings: &Rings, pass: Pass, cut_from: usize, spots: &mut Option<Vec<P>>) {
    let (op, field, radius) = (rings.op, rings.field, rings.radius);
    rings.ring(e, radius, pass);
    // Then what the larger tool couldn't reach: corners and slots too narrow for it.
    // Both tools are worked out in one go.
    if let Some(big) = &op.last_clearance() {
        let big_r = big.dia / 2.0;
        let rest = spots.get_or_insert_with(|| {
            leftovers_after(field, op.tool.dia / 2.0, radius, op.allowance, &e.moves[cut_from..], Some((big_r, big_r + op.allowance)))
        });
        e.retract();
        cut_spots(e, rest, pass.z, &Clearance::new(field, radius, toolpath_tolerance(op)));
    }
}

/// The levels of a pocket's rings, as little under a stepover apart as it takes for them to share the way
/// from the wall to the middle of the pocket's widest part. The middle itself is no ring: a stroke
/// cuts it when the last ring leaves something there.
fn even_levels(field: &Field, radius: f64, step: f64) -> Vec<f64> {
    let widest = field.d.iter().fold(0.0, |most: f64, d| most.max(f64::from(*d)));
    let width = widest - radius;
    let rings = (width / step - SAME_NUMBER_OF_RINGS).ceil();
    if rings < 1.0 {
        return ring_levels(field, radius, step);
    }
    let mut levels = ring_levels(field, radius, width / rings);
    levels.truncate(rings as usize);
    levels
}

/// The levels of a pocket's rings: from the wall inwards, a stepover apart, while any ring is left.
fn ring_levels(field: &Field, radius: f64, step: f64) -> Vec<f64> {
    let mut levels = Vec::new();
    let mut level = radius;
    while !field.contours(level).is_empty() {
        levels.push(level);
        level += step;
    }
    levels
}

/// A plunge with a hair of movement at each place only just as wide as the tool, at height `z`.
fn snug_circles(e: &mut Emit, op: &Op, snug: &[P], z: f64) {
    // There, a circle of a hundredth of the tool's radius, as the saved test job has (a 3 mm
    // hole with a 3 mm end mill: a circle 0.015 mm round its middle). Its size is estimated
    // from that one job; it is only a plunge with a hair of movement.
    for c in snug {
        let r = op.tool.dia / 2.0 * SNUG_CIRCLE_SHARE;
        e.go_to(c[0] + r, c[1], z);
        for k in 1..=16 {
            let a = std::f64::consts::TAU * k as f64 / 16.0 * if op.climb { 1.0 } else { -1.0 };
            e.feed(c[0] + r * a.cos(), c[1] + r * a.sin(), z);
        }
    }
}

/// What's ticked, or only the order of selection when that's what the form asks for.
pub(super) fn wanted_order(op: &Op, choices: OrderChoices) -> OrderChoices {
    if op.order == Order::AsDrawn && !choices.selection {
        return OrderChoices { selection: true, left_to_right: false, bottom_to_top: false, grid: false, shortest: false };
    }
    choices
}
