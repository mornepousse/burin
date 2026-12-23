//! Shift held while dragging a point with the node tool: the point lines up, across and up, with the
//! other points of its own shape.

use crate::geom::P;
use crate::project::snap::{lined_up, SnapKind};
use crate::project::Prim;
use crate::ui::app::Work;

/// How near, in screen pixels, a point being dragged comes to another's line before it is caught.
pub(in crate::ui::drawing) const LINE_UP_REACH_PX: f64 = 6.0;

/// Where a plain shape's point (`path`, `index`) dragged to `w` goes, lined up within `tight` with the
/// shape's points that stay put (not those in `along`, which move with it); and what it lines up with.
pub(in crate::ui::drawing) fn line_up_point(
    work: &Work,
    id: u64,
    (path, index): (usize, usize),
    along: &[usize],
    w: P,
    tight: f64,
) -> (P, [Option<P>; 2]) {
    let Some(v) = work.doc.vectors.iter().find(|v| v.id() == id) else { return (w, [None, None]) };
    let still = v.paths.iter().enumerate().flat_map(|(pi, q)| {
        q.pts.iter().enumerate().filter(move |(ni, _)| pi != path || (*ni != index && !along.contains(ni))).map(|(_, p)| *p)
    });
    line_up_among(still, w, tight)
}

/// The same for a curve's anchor `k`, with the curve's other anchors (their handles don't count).
pub(in crate::ui::drawing) fn line_up_anchor(work: &Work, id: u64, k: usize, along: &[usize], w: P, tight: f64) -> (P, [Option<P>; 2]) {
    let Some(v) = work.doc.vectors.iter().find(|v| v.id() == id) else { return (w, [None, None]) };
    let Prim::Bezier { anchors, .. } = v.prim() else { return (w, [None, None]) };
    let still = anchors.iter().enumerate().filter(|(j, _)| *j != k && !along.contains(j)).map(|(_, a)| a.at);
    line_up_among(still, w, tight)
}

/// `w` with its X and its Y each taken to those of the nearest of `points` within `tight`.
fn line_up_among(points: impl Iterator<Item = P>, w: P, tight: f64) -> (P, [Option<P>; 2]) {
    let keys: Vec<(P, SnapKind)> = points.map(|p| (p, SnapKind::Point)).collect();
    match lined_up(&keys, w, tight, [None, None]) {
        Some(hit) => (hit.at, hit.along),
        None => (w, [None, None]),
    }
}
