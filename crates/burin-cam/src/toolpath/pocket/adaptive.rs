//! Adaptive clearing: the cutter moves on in small steps, each taking no more than its load.

use super::helix::helix_down;
use super::rings::Rings;
use super::stock::{Stock, MOST_STARTS};
use super::types::{Bites, Pass};
use super::*;

/// How much of the stepover's width an adaptive step may bite, at most: the angle search stops at
/// the first direction that would take more.
const ADAPTIVE_STEP_SHARE: f64 = 0.5;

/// How much of the toolpath's tolerance a cut of an adaptive pocket may come nearer a wall than
/// asked. Burin's choice: the pass round the wall keeps about as close.
pub(in crate::toolpath) const ADAPTIVE_WALL_SHARE: f64 = 0.5;

/// One depth of an adaptive pocket: the adaptive paths, worked out once (`paths`) and cut at every
/// depth, then a pass round the wall. `entry`: the middle and the radius of the helix the first
/// cut comes down in.
pub(super) fn adaptive_pass(e: &mut Emit, rings: &Rings, pass: Pass, entry: Option<(P, f64)>, paths: &mut Option<Vec<(Vec<P>, bool)>>) {
    let (op, field, radius, step) = (rings.op, rings.field, rings.radius, rings.step);
    let (z, previous) = (pass.z, pass.from);
    let helix = entry.map_or(0.0, |(_, r)| r);
    // A cut may come nearer a wall than asked by half the tolerance, as the pass round the wall does.
    let walls = (op.paths.as_slice(), toolpath_tolerance(op) * ADAPTIVE_WALL_SHARE);
    let paths = paths.get_or_insert_with(|| adaptive_paths(field, walls, op.tool.dia / 2.0, radius, step, op.climb, entry));
    for (k, (pts, stay_down)) in paths.iter().enumerate() {
        let Some(first) = pts.first() else { continue };
        if k == 0 && helix > field.cell {
            // The first cut then comes down in that helix rather than straight.
            helix_down(e, op, *first, helix, previous, z);
        } else if *stay_down && k > 0 && (e.last()[2] - z).abs() < burin_geometry::geom::SAME {
            e.join(first[0], first[1], z);
        } else {
            e.go_to(first[0], first[1], z);
        }
        for p in &pts[1..] {
            e.feed(p[0], p[1], z);
        }
    }
    // A last pass round the wall leaves it clean.
    rings.ring(e, radius, Pass { z, from: z });
}

/// Adaptive clearing: the material left is kept on a grid, and the cutter moves on in small
/// steps, each time turning to the direction where it removes no more than `load` across its
/// path, keeping the material on its right for climb cutting (left for conventional). When
/// nothing is left within reach it goes on to the nearest place where material starts. Returns
/// the paths in order, each with whether the way to it from the end of the one before stays in
/// cleared ground. `entry` is the middle and the radius of the helix the first cut comes down in
/// (`adaptive_helix`); with none the first cut starts where the grid is deepest. `walls` are the
/// pocket's shapes and how much nearer them than `centre_at` the cutter's middle may come: the
/// grid of distances says where the cutter may be, and near a wall the shapes themselves have
/// the last word, all along each step and not only where it ends.
pub(in crate::toolpath) fn adaptive_paths(
    field: &Field,
    walls: (&[Path], f64),
    tool: f64,
    centre_at: f64,
    load: f64,
    climb: bool,
    entry: Option<(P, f64)>,
) -> Vec<(Vec<P>, bool)> {
    let Some(mut stock) = Stock::new(field, walls, tool, centre_at) else { return Vec::new() };
    let cell = stock.cell;
    let step = (tool / 4.0).max(cell);
    let bites = bites_for(&stock, tool, load, step, climb);
    let mut out: Vec<(Vec<P>, bool)> = Vec::new();
    // Start where the pocket is deepest: the most room around the first cut.
    let mut p = entry.map_or_else(|| stock.deepest(), |(middle, _)| middle);
    let mut heading = 0.0f64;
    stock.clear(p);
    // A helix down has already cleared the ring round the start.
    if let Some((_, helix)) = entry.filter(|(_, helix)| *helix > 0.0) {
        stock.clear_circle(p, helix);
    }
    let mut path = vec![p];
    let mut stay_down = false;
    let mut guard = 0usize;
    while guard < 400_000 {
        guard += 1;
        if let Some((a, q, _)) = stock.next_step(p, heading, &bites, path.len() < 3) {
            // Clear along the step, not only at its end.
            let n = ((step / cell).ceil() as usize).max(1);
            stock.clear_between(p, q, 1, n);
            p = q;
            heading = a;
            path.push(p);
            continue;
        }
        // Nothing to take here: on to the nearest place where material starts.
        if !path.is_empty() {
            out.push((std::mem::take(&mut path), stay_down));
        }
        path.clear();
        if stock.left < bites.floor {
            break;
        }
        let Some((q, a, reached)) = move_on(&mut stock, p, &bites, tool) else { break };
        (p, heading, stay_down) = (q, a, reached);
        path = vec![p];
    }
    if !path.is_empty() {
        out.push((path, stay_down));
    }
    out
}

/// What a step of length `step` may take, for a cutter of radius `tool` that removes no more than
/// `load` across its path.
fn bites_for(stock: &Stock, tool: f64, load: f64, step: f64, climb: bool) -> Bites {
    let cell = stock.cell;
    // Cells a step may take: the load across the step's length, plus the front of the cutter.
    let target = ((load.min(tool * 2.0) * step) / (cell * cell)).max(1.0) * (1.0 + ADAPTIVE_STEP_SHARE);
    let side = if climb { -1.0 } else { 1.0 };
    let floor = (stock.disc.len() as f64 * 0.01).max(1.0) as usize;
    Bites { step, target, floor, side }
}

/// Moves on from `p`, where nothing is left to take, to the nearest place where material starts,
/// and clears what the cutter takes getting there. Returns that place, the heading to set off on,
/// and whether the way there stays in cleared ground; None when there is nowhere to start.
fn move_on(stock: &mut Stock, p: P, bites: &Bites, tool: f64) -> Option<(P, f64, bool)> {
    let starts = stock.starts_from(p, bites);
    if starts.is_empty() {
        return None;
    }
    // Of the nearest few, the first the cutter can reach without lifting, else the nearest.
    let nearest = starts[0];
    let found = starts
        .iter()
        .take(MOST_STARTS)
        .take_while(|s| s.0 <= nearest.0 * 4.0 + tool * 2.0)
        .find(|s| stock.way_clear(p, s.1, bites.target))
        .copied();
    let (d, q) = found.unwrap_or(nearest);
    let stay_down = found.is_some();
    let n = ((d / stock.cell).ceil() as usize).max(1);
    if stay_down {
        stock.clear_between(p, q, 0, n);
    }
    // Head along the edge of the material, with it on the cutting side.
    let heading = stock.towards_material(q) - bites.side * std::f64::consts::FRAC_PI_2;
    // Coming down here takes what's in reach, so the search always moves on.
    stock.clear(q);
    Some((q, heading, stay_down))
}
