//! V-carving: the V-bit's depth following the shape's width, and prism carving.

use super::*;
use carve::Carve;
use grid::{finest_cell, middle_reach};
use types::RingPasses;

pub(super) use grid::grow_marks;
pub(super) use limits::carve_depth;
pub use limits::{carve_below_point, carve_held, carve_limit, CarveStop};

mod carve;
mod grid;
mod limits;
mod types;

/// Below this angle a tool has no V to carve with.
pub const FLAT_TOOL_ANGLE: f64 = 1.0;

pub(super) fn vcarve(e: &mut Emit, op: &Op, job: &JobSize) {
    let half = (op.tool.angle.to_radians() / 2.0).tan().max(1e-3);
    let Some(field) = Field::build(&op.paths, op.tool.dia, 900) else { return };
    let reach = op.tool.dia / 2.0;
    // A ball nose carves by its own profile, as a V-bit does by its angle.
    if op.kind == OpKind::VCarve && op.tool.kind == ToolKind::BallNose && op.clearance_tool.is_none() {
        profile_carve(e, op, job.thickness());
        return;
    }
    if op.tool.angle < FLAT_TOOL_ANGLE && op.kind == OpKind::VCarve {
        // An end mill can't carve a slope: it follows each shape once, its radius inside, at the
        // flat depth, as the saved jobs show (a 2 mm end mill: every cut 1.0 mm inside the letters,
        // at the flat depth, one trace per outline). Passes by the tool's pass depth are Burin's.
        // Never below the bottom of the material.
        let (depth, _) = carve_limit(op, job.thickness());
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
            let limit = reach + ct.dia / 2.0;
            let step = step_of(op).max(field.cell);
            let reached = middle_reach(&field, reach + step, limit);
            let mut level = reach + step;
            while level < limit {
                let mut band = field.clone();
                for (i, v) in band.d.iter_mut().enumerate() {
                    *v = (*v - level as f32).min(limit as f32 - reached[i]);
                }
                rings.extend(band.contours(0.0).into_iter().map(|pts| oriented(pts, op.climb)));
                level += step;
            }
        }
        // The flat bottom is cleared by the same end mill going on inwards, a ring every
        // stepover, until nothing is left.
        if op.clear_flat && op.flat_depth > 0.0 {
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
        }
        for d in passes_for(depth, op.tool.pass_depth, false) {
            let z = -(op.start_depth + d);
            for pts in &rings {
                e.go_to(pts[0][0], pts[0][1], z);
                walk(e, pts, true, z, op, None, None);
                e.retract();
            }
        }
        return;
    }
    if op.kind == OpKind::VCarve {
        profile_carve(e, op, job.thickness());
        return;
    }
    // Fine enough to trace the middle of thin strokes, which set how deep the V goes.
    let step = (op.tool.dia * op.tool.stepover).min(op.tool.dia * 0.02).max(field.cell * 0.5);
    let limit = if op.kind == OpKind::Prism {
        op.cut_depth
    } else if op.flat_depth > 0.0 {
        op.flat_depth
    } else {
        f64::MAX
    };
    let mut level = field.cell * 0.25;
    loop {
        let found = field.contours(level);
        if found.is_empty() {
            break;
        }
        let z = -(op.start_depth + (level.min(reach) / half).min(limit));
        for pts in found {
            let pts = oriented(pts, op.climb);
            e.go_to(pts[0][0], pts[0][1], z);
            walk(e, &pts, true, z, op, None, None);
            e.retract();
        }
        level += step;
    }
}

/// A V-carve by the tool's own profile (a V-bit, or a ball nose): the full depth is the middle's distance from the outline over the
/// tangent of half the angle (a 3.8 mm hole, 60 degree bit: 6.58 mm), and no deeper than
/// `carve_limit` lets it: the flat depth, a ball's radius, the material. Where that is
/// deeper than the pass depth, every whole pass depth above it is cleared first: a ring where the
/// V touches the outline at that depth (depth × tan(half angle) in), then rings a clearing step
/// further in each while any are left, cut from the inside out in one go. The
/// last pass walks the middle line at its own depth: in a round hole, a plunge
/// in the middle.
fn profile_carve(e: &mut Emit, op: &Op, thickness: f64) {
    let Some(field) = Field::build_to(&op.paths, op.tool.dia, 900, finest_cell(op)) else { return };
    // The tool's profile: how far in from the outline its side touches at a depth
    // (for a V-bit, depth × tan(half the angle); for a ball nose, the
    // ball's radius at that height, then the tool's radius below it), and how deep it goes where
    // the middle is a distance in (distance / tan; for a ball nose, from
    // the ball's profile, and no deeper than the ball's radius beyond it).
    let radius = op.tool.dia / 2.0;
    let half = (op.tool.angle.to_radians() / 2.0).tan().max(1e-3);
    let ball = op.tool.kind == ToolKind::BallNose;
    // How deep it may go at all: the flat depth when asked for, a ball's own radius and the
    // material. Wider parts are cut flat there.
    let (cap, _) = carve_limit(op, thickness);
    let join = toolpath_tolerance(op) * 10.0 + field.cell * 1.5;
    let carve = Carve { op, field: &field, radius, half, ball, cap, join };
    let deepest_middle = carve.deepest_middle();
    let full = carve.full_depth();
    // Capped where the middle lies further in than the tool's side reaches at its full depth.
    let capped = deepest_middle - op.allowance > carve.offset_at(full) + crate::geom::NEAR;
    // Between passes the tool's clearing stepover, else its usual one;
    // at the full depth, its usual stepover.
    let usual = (op.tool.dia * op.tool.stepover).max(field.cell);
    let clearing = if op.tool.clear_step > 0.0 { op.tool.clear_step.max(field.cell) } else { usual };
    // Every whole pass depth above the full depth, then, where the tool can't reach the middle
    // (a flat depth, or a ball's radius), the full depth itself, cleared by rings.
    let pass = op.tool.pass_depth;
    let mut depths: Vec<f64> = Vec::new();
    let mut k = 1;
    while pass > 0.0 && k as f64 * pass < full - crate::geom::SAME {
        depths.push(k as f64 * pass);
        k += 1;
    }
    let passes = depths.len();
    if capped {
        depths.push(full);
    }
    // How deep the walk goes at a point, and how near two of its pieces' ends must be to be one cut
    // (the tolerance times 10.0).
    let mut walks = carve.middle_walks(full, capped);
    carve.cut_rings(e, RingPasses { depths, passes, capped, clearing, usual }, &mut walks);
    carve.cut_walks(e, walks);
}
