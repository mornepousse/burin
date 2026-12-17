//! Screw holes in the fingers of a jointed piece, and the checks that the screws, the bolts and their
//! nuts fit the board, the fingers and the cutter.

use super::common::Common;
use super::piece::Piece;
use super::problem::MakerProblem;
use crate::boxes::edge::Edge;
use crate::boxes::outline::on_edge;
use crate::geom::{segment_cross, P};

/// The piece with a hole in the middle of each of its own fingers, halfway into the board's
/// thickness from the edge: through the finger into the end of the piece it meets. A hole not wider
/// than the cutter is drilled; a wider one is cut out.
pub(super) fn screwed(piece: Piece, edges: &[Edge; 4], common: &Common) -> Piece {
    let Some(diameter) = common.assembly().screws() else { return piece };
    let depth = common.thickness() / 2.0;
    let mut piece = piece;
    for (i, edge) in edges.iter().enumerate() {
        for along in edge.screw_spots() {
            let at = on_edge(edges, i, [along, depth]);
            if diameter > common.cutter() {
                piece = piece.with_cut(round_hole(at, diameter / 2.0));
            } else {
                piece = piece.with_drill(at, diameter);
            }
        }
    }
    piece
}

/// How many points a screw hole cut out is drawn with: a hundredth of a millimetre from a true circle at 5 mm, and
/// a model with hundreds of screws is still quick to check.
const ROUND_HOLE_POINTS: usize = 32;

/// A circle going clockwise, as a hole through a board does.
fn round_hole(centre: P, radius: f64) -> Vec<P> {
    let point = |k: usize| {
        let angle = -std::f64::consts::TAU * k as f64 / ROUND_HOLE_POINTS as f64;
        [centre[0] + radius * angle.cos(), centre[1] + radius * angle.sin()]
    };
    (0..ROUND_HOLE_POINTS).map(point).collect()
}

/// Refuses screws, bolts and nuts that don't fit the fingers of `edges`, every jointed direction of
/// the model, nor the board, nor the cutter. Glued, nothing is refused.
pub(super) fn fit(edges: &[Edge], common: &Common) -> Result<(), MakerProblem> {
    let Some(diameter) = common.assembly().screws() else { return Ok(()) };
    let sizes_are_sizes = |v: f64| v.is_finite() && v > 0.0;
    if !sizes_are_sizes(diameter) {
        return Err(MakerProblem::NoRoom { what: "Every size must be more than zero." });
    }
    let t = common.thickness();
    let room = edges.iter().map(|e| e.finger(common.play())).fold(t, f64::min);
    if diameter >= room {
        return Err(MakerProblem::ScrewsTooBig { under: room });
    }
    let (Some(slot), Some(nut)) = (common.nut_slot(), common.assembly().nut()) else { return Ok(()) };
    if ![nut.width, nut.thickness, nut.length].into_iter().all(sizes_are_sizes) {
        return Err(MakerProblem::NoRoom { what: "Every size must be more than zero." });
    }
    if slot.pocket[0] <= 0.0 {
        return Err(MakerProblem::BoltsTooShort { least: nut.length - slot.pocket[0] });
    }
    let smallest = edges.iter().map(Edge::length).fold(f64::MAX, f64::min);
    if slot.reach + t >= (smallest - 2.0 * t) / 2.0 {
        return Err(MakerProblem::BoltsTooLong);
    }
    let narrowest = (2.0 * slot.channel).min(slot.pocket[1] - slot.pocket[0]);
    if narrowest < common.cutter() {
        return Err(MakerProblem::NutSlotsTooNarrow { width: narrowest, cutter: common.cutter() });
    }
    // The pocket, wider than the nut, stays within the width of one finger.
    if edges.iter().any(|e| 2.0 * slot.nut >= e.step()) {
        return Err(MakerProblem::NutsTooWide);
    }
    Ok(())
}

/// Refuses pieces whose outline, or the outline of a cut-out or a pocket in them, crosses itself, naming the
/// piece: fingers, slots for nuts or a handle that run into each other, a slot too narrow for its reliefs.
pub(super) fn outlines_clear(pieces: &[Piece]) -> Result<(), MakerProblem> {
    for piece in pieces {
        let pockets = piece.pockets().iter().map(|(pocket, _)| pocket);
        let inner = piece.cuts().iter().chain(pockets);
        let outline_crosses = crosses_itself(piece.outline());
        if outline_crosses || inner.into_iter().any(|points| crosses_itself(points)) {
            return Err(MakerProblem::OutlineCrosses { piece: piece.name() });
        }
    }
    Ok(())
}

/// Whether two lines of a closed loop that don't follow each other meet. Lines whose boxes don't meet are
/// left alone: a piece with many fingers has thousands of them.
pub(super) fn crosses_itself(points: &[P]) -> bool {
    let n = points.len();
    let boxes: Vec<[f64; 4]> = (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            [a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1])]
        })
        .collect();
    for i in 0..n {
        for j in i + 2..n {
            let neighbours = i == 0 && j == n - 1;
            let (p, q) = (boxes[i], boxes[j]);
            let apart = p[0] > q[2] || q[0] > p[2] || p[1] > q[3] || q[1] > p[3];
            if !neighbours && !apart && segment_cross(points[i], points[(i + 1) % n], points[j], points[(j + 1) % n]).is_some() {
                return true;
            }
        }
    }
    false
}
