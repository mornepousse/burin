//! How deep a carving may go, what stops it, and what the finished toolpath tells of that.

use super::carve::Carve;
use super::grid::finest_cell;
use super::*;

/// What keeps a carving from going deeper where its shapes are wide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CarveStop {
    /// The depth the person asked for: the flat depth, or an end mill's depth.
    Asked,
    /// A ball nose's own radius, below which it has no curve to carve with.
    Ball,
    /// The bottom of the material.
    Material,
}

/// The deepest a V-carve may go below its start depth, and what sets that: the smallest of the
/// depth asked for, a ball's radius and what is left of the material under the start depth.
/// Wider parts of the shapes are cut flat there, as with a flat depth. `thickness`: the
/// material's. A V-bit's cone is no limit: in passes, the straight part above it follows the
/// point down (`carve_below_point` tells of it).
pub fn carve_limit(op: &Op, thickness: f64) -> (f64, CarveStop) {
    let radius = op.tool.dia / 2.0;
    let mut limit = (f64::MAX, CarveStop::Asked);
    if !carved_by_profile(op) {
        limit.0 = if op.flat_depth > 0.0 { op.flat_depth } else { op.cut_depth }.max(0.0);
    } else {
        if op.flat_depth > 0.0 {
            limit.0 = op.flat_depth;
        }
        if op.tool.kind == ToolKind::BallNose && radius < limit.0 {
            limit = (radius, CarveStop::Ball);
        }
    }
    let material = (thickness - op.start_depth).max(0.0);
    if material < limit.0 {
        limit = (material, CarveStop::Material);
    }
    limit
}

/// How deep below the material's top a V-carve goes at its deepest: as deep as the widest place
/// of its shapes asks of the bit, and no deeper than `carve_limit` lets it. Without shapes yet,
/// the depth asked for, if any.
pub(in crate::cam::toolpath) fn carve_depth(op: &Op, thickness: f64) -> f64 {
    let (limit, _) = carve_limit(op, thickness);
    if !carved_by_profile(op) {
        return op.start_depth + limit;
    }
    let Some(field) = Field::build_to(&op.paths, op.tool.dia, 900, finest_cell(op)) else {
        return op.start_depth + if op.flat_depth > 0.0 { limit } else { 0.0 };
    };
    let (radius, half) = (op.tool.dia / 2.0, (op.tool.angle.to_radians() / 2.0).tan().max(1e-3));
    let carve = Carve { op, field: &field, radius, half, ball: op.tool.kind == ToolKind::BallNose, cap: limit, join: 0.0 };
    op.start_depth + carve.full_depth()
}

/// When the material, rather than the person, stopped this V-carve going as deep as its shapes
/// are wide or as its flat depth asks: the depth below the start depth it was held to.
/// `moves`: the toolpath as made, which tells whether that depth was reached.
pub fn carve_held(op: &Op, moves: &[Move], thickness: f64) -> Option<f64> {
    if op.kind != OpKind::VCarve || op.project {
        return None;
    }
    let (limit, stop) = carve_limit(op, thickness);
    (stop == CarveStop::Material && deepest_move(moves) - op.start_depth >= limit - same_spot_of(op)).then_some(limit)
}

/// When this V-carve goes deeper below its start depth than the cone of its V-bit is high (from
/// the bit's diameter and angle): that depth and the cone's height. Below the cone the straight
/// part of the bit cuts, in what the passes above have opened.
pub fn carve_below_point(op: &Op, moves: &[Move]) -> Option<(f64, f64)> {
    if op.kind != OpKind::VCarve || op.project || op.tool.kind == ToolKind::BallNose || op.tool.angle < FLAT_TOOL_ANGLE {
        return None;
    }
    let cone = op.tool.dia / 2.0 / (op.tool.angle.to_radians() / 2.0).tan().max(1e-3);
    let depth = deepest_move(moves) - op.start_depth;
    (depth > cone + same_spot_of(op)).then_some((depth, cone))
}

/// Whether this V-carve is cut by the tool's own profile (a V-bit's slope, a ball's curve) rather
/// than by an end mill following the outlines.
fn carved_by_profile(op: &Op) -> bool {
    (op.tool.kind == ToolKind::BallNose && op.clearance_tool.is_none()) || op.tool.angle >= FLAT_TOOL_ANGLE
}

/// Closer than this counts as the same spot, in the tool's unit.
fn same_spot_of(op: &Op) -> f64 {
    if op.tool.metric {
        SAME_SPOT_MM
    } else {
        SAME_SPOT_MM / 25.4
    }
}
