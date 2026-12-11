//! V-carving: the V-bit's depth following the shape's width, and prism carving.

use super::*;
use carve::Carve;
use end_mill::end_mill_carve;
use grid::finest_cell;
use types::RingPasses;

pub(super) use grid::grow_marks;
pub(super) use limits::carve_depth;
pub use limits::{carve_below_point, carve_held, carve_limit, CarveStop};

mod carve;
mod end_mill;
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
        end_mill_carve(e, op, &field, reach, job.thickness());
        return;
    }
    if op.kind == OpKind::VCarve {
        profile_carve(e, op, job.thickness());
        return;
    }
    level_carve(e, op, &field, reach, half);
}

/// A prism or a carving by levels: the rings at every level from the outline in, each at the
/// depth the V reaches there, no deeper than asked.
fn level_carve(e: &mut Emit, op: &Op, field: &Field, reach: f64, half: f64) {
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
    let capped = deepest_middle - op.allowance > carve.offset_at(full) + crate::geometry::geom::NEAR;
    // Between passes the tool's clearing stepover, else its usual one;
    // at the full depth, its usual stepover.
    let usual = (op.tool.dia * op.tool.stepover).max(field.cell);
    let clearing = if op.tool.clear_step > 0.0 { op.tool.clear_step.max(field.cell) } else { usual };
    // Every whole pass depth above the full depth, then, where the tool can't reach the middle
    // (a flat depth, or a ball's radius), the full depth itself, cleared by rings.
    let pass = op.tool.pass_depth;
    let mut depths: Vec<f64> = Vec::new();
    let mut k = 1;
    while pass > 0.0 && k as f64 * pass < full - crate::geometry::geom::SAME {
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
