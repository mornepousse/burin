//! Part of a curve made an arc or smoothed, everything else left as it was.

use super::circle::Circle;
use super::pieces::turned;
use super::run::{arc_cubics, distance_to_line, Made};
use super::{anchors_along, FitHow, Fitted};
use crate::geometry::bezier::vectors::{len, sub};
use crate::geometry::bezier::{part_points, put_part, Anchor};
use crate::geometry::geom::P;

/// The farthest round a straight step may turn between two curves' points, for a smooth meeting:
/// how far apart two ways must be to count as one, in radians.
const IN_LINE: f64 = 0.02;

/// The line from anchor `from` on to anchor `to` (past the start, on a loop) made one arc of a
/// circle between these two, as near as it can be to what it replaces. The curve's anchors then,
/// the arc's radius and how far it strays from what was there; none if that is straight.
pub fn arc_part(anchors: &[Anchor], closed: bool, from: usize, to: usize, tol: f64) -> Option<(Vec<Anchor>, f64, f64)> {
    let pts = part_points(anchors, closed, from, to);
    if len(sub(pts[0], *pts.last()?)) <= crate::geometry::geom::SAME {
        return None;
    }
    let circle = Circle::nearest(&pts)?.through_ends(&pts);
    let round: f64 = pts.windows(2).map(|w| turned(circle.angle(w[0]), circle.angle(w[1]))).sum();
    let cubics = arc_cubics(circle, round > 0.0, &pts, None, None, tol);
    let smooth = vec![true; cubics.len()];
    let arc = Fitted::joined(vec![Made { cubics, smooth, smooth_start: false }], false).anchors;
    let gap = pts.iter().map(|p| circle.off(*p).abs()).fold(0.0, f64::max);
    Some((smooth_meetings(put_part(anchors, closed, from, to, &arc), closed), circle.r, gap))
}

/// The line from anchor `from` on to anchor `to` fitted, and how far it strays from what was there.
pub fn smooth_part(anchors: &[Anchor], closed: bool, from: usize, to: usize, how: FitHow) -> (Vec<Anchor>, f64) {
    let pts = part_points(anchors, closed, from, to);
    let n = anchors.len();
    let way = |a: P, b: P| (len(sub(b, a)) > crate::geometry::geom::SAME).then(|| sub(b, a));
    // How the curve arrives at the part, and leaves it: along its handle, or from the anchor beside.
    let before = (closed || from > 0).then(|| {
        let (a, b) = (anchors[(from + n - 1) % n], anchors[from]);
        way(b.back, b.at).or_else(|| way(a.on, b.at))
    });
    let after = (closed || to + 1 < n).then(|| {
        let (a, b) = (anchors[to], anchors[(to + 1) % n]);
        way(a.at, a.on).or_else(|| way(a.at, b.back))
    });
    let part = anchors_along(&pts, [before.flatten(), after.flatten()], how);
    let new = crate::geometry::bezier::sample(&part, false);
    let gap = pts.iter().map(|p| distance_to_line(*p, &new)).chain(new.iter().map(|p| distance_to_line(*p, &pts))).fold(0.0, f64::max);
    (smooth_meetings(put_part(anchors, closed, from, to, &part), closed), gap)
}

/// Marks smooth the anchors whose handles are in line, and as corners those whose handles aren't
/// (a straight side counts as a handle), where the new part meets the rest.
fn smooth_meetings((mut anchors, ends): (Vec<Anchor>, [usize; 2]), closed: bool) -> Vec<Anchor> {
    let n = anchors.len();
    for k in ends {
        let a = anchors[k];
        let inner = closed || (k > 0 && k + 1 < n);
        let (p, q) = (anchors[(k + n - 1) % n], anchors[(k + 1) % n]);
        let into = if a.back == a.at { sub(a.at, p.on) } else { sub(a.at, a.back) };
        let out = if a.on == a.at { sub(q.back, a.at) } else { sub(a.on, a.at) };
        let straight = a.back == a.at && a.on == a.at;
        anchors[k].smooth = inner && !straight && turned(into[1].atan2(into[0]), out[1].atan2(out[0])).abs() < IN_LINE;
        anchors[k].smart = false;
    }
    anchors
}
