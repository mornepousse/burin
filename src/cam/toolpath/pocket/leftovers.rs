//! What a pocket's passes leave uncut: where the tool has to go to clear it.

use super::covered::Covered;
use super::*;

/// Where the tool has to go to clear what the given moves left in a pocket: the middle of a bend or
/// a point, say, too far from any pass. A spot the tool can't reach without cutting into a wall is
/// left: a round tool can't get into a sharp corner.
pub(in crate::cam::toolpath) fn leftovers(field: &Field, tool: f64, centre_at: f64, allowance: f64, moves: &[Move]) -> Vec<P> {
    leftovers_after(field, tool, centre_at, allowance, moves, None)
}

/// The same, after a larger tool has cleared all it could: `cleared` is its radius and how far
/// from the walls its centre may go. Whatever lies within its radius of a place its centre reaches
/// is taken as gone; what's left (corners and slots too narrow for it) is what this tool clears.
pub(super) fn leftovers_after(
    field: &Field,
    tool: f64,
    centre_at: f64,
    allowance: f64,
    moves: &[Move],
    cleared: Option<(f64, f64)>,
) -> Vec<P> {
    let mut floor = Covered::new(field, tool);
    if let Some((big, big_at)) = cleared {
        floor.clear_by_larger(big, big_at);
    }
    floor.stamp_moves(moves, (tool / 8.0).max(crate::geometry::geom::NEAR));
    // Deepest in the pocket first, so that each spot clears as much as it can.
    let left = floor.uncut(allowance);
    let mut spots = Vec::new();
    for (ix, iy, inside) in left {
        if floor.is_covered(ix, iy) {
            continue;
        }
        let p = floor.at(ix, iy);
        // The nearest place the tool fits, if any is close enough to reach this.
        let spot = if inside >= centre_at { Some(p) } else { floor.fit_near(p, tool, centre_at) };
        if let Some(q) = spot {
            floor.stamp(q);
            spots.push(q);
            if spots.len() >= 5000 {
                break;
            }
        }
    }
    spots
}
