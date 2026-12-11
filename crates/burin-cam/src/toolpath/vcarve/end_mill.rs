//! Carving with an end mill, which has no slope: the ring a radius inside each shape, the narrow parts a clearing tool can't enter, and the flat bottom.

use super::grid::middle_reach;
use super::*;

/// A V-carve asked of an end mill, of radius `reach`: its rings, cut at each pass depth down to
/// the flat depth. `thickness`: the material's.
pub(super) fn end_mill_carve(e: &mut Emit, op: &Op, field: &Field, reach: f64, thickness: f64) {
    // An end mill can't carve a slope: it follows each shape once, its radius inside, at the
    // flat depth, as the saved jobs show (a 2 mm end mill: every cut 1.0 mm inside the letters,
    // at the flat depth, one trace per outline). Passes by the tool's pass depth are Burin's.
    // Never below the bottom of the material.
    let (depth, _) = carve_limit(op, thickness);
    if depth <= 0.0 {
        return;
    }
    // Only the ring a radius inside, as in the saved jobs. With a flat bottom rings
    // one stepover further in (levels `L + k * step`) might be added, yet the saved jobs
    // clear nothing in the middle of big letters, so what stops it isn't known yet.
    let mut rings: Vec<Vec<P>> = field.contours(reach).into_iter().map(|pts| oriented(pts, op.climb)).collect();
    // With a clearing tool, the end mill also cuts where that tool can't get in: rings at
    // L + k * stepover (k from 1) below L + the clearing tool's radius, each only along the
    // parts of the shape too narrow for a disc of that size.
    if let (Some(ct), true) = (&op.last_clearance(), op.flat_depth > 0.0) {
        rings.extend(narrow_rings(op, field, reach, reach + ct.dia / 2.0));
    }
    // The flat bottom is cleared by the same end mill going on inwards, a ring every
    // stepover, until nothing is left.
    if op.clear_flat && op.flat_depth > 0.0 {
        rings.extend(flat_rings(op, field, reach));
    }
    for d in passes_for(depth, op.tool.pass_depth, false) {
        let z = -(op.start_depth + d);
        for pts in &rings {
            e.go_to(pts[0][0], pts[0][1], z);
            walk(e, pts, true, z, op, None, None);
            e.retract();
        }
    }
}

/// The rings a stepover apart from one stepover inside the first ring (at `reach`) up to `limit`
/// from the outline, each only along the parts of the shapes too narrow for a tool whose middle
/// stays `limit` in.
fn narrow_rings(op: &Op, field: &Field, reach: f64, limit: f64) -> Vec<Vec<P>> {
    let mut rings: Vec<Vec<P>> = Vec::new();
    let step = step_of(op).max(field.cell);
    let reached = middle_reach(field, reach + step, limit);
    let mut level = reach + step;
    while level < limit {
        let mut band = field.clone();
        for (i, v) in band.d.iter_mut().enumerate() {
            *v = (*v - level as f32).min(limit as f32 - reached[i]);
        }
        rings.extend(band.contours(0.0).into_iter().map(|pts| oriented(pts, op.climb)));
        level += step;
    }
    rings
}

/// The rings that clear the flat bottom: a stepover apart from one stepover inside the first
/// ring (at `reach`), while any is left.
fn flat_rings(op: &Op, field: &Field, reach: f64) -> Vec<Vec<P>> {
    let mut rings: Vec<Vec<P>> = Vec::new();
    let step = step_of(op).max(field.cell);
    let mut level = reach + step;
    loop {
        let found = field.contours(level);
        if found.is_empty() {
            break;
        }
        rings.extend(found.into_iter().map(|pts| oriented(pts, op.climb)));
        level += step;
    }
    rings
}
