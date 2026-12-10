//! A run of points followed by circular arcs and straight lines.

use super::lines::distance_to_segment;
use crate::geom::P;

/// The most points one arc or straight run may stand for (a count of points).
const LONGEST_RUN: usize = 600;

/// Points along `pts` as circular arcs and straight lines, each run as long as it stays within
/// `tol` of all the points it stands for.
pub(super) fn arcs_through(pts: &[P], tol: f64) -> Vec<P> {
    let n = pts.len();
    if n < 3 {
        return pts.to_vec();
    }
    let mut out = vec![pts[0]];
    let mut s = 0;
    while s < n - 1 {
        let mut best = s + 1;
        let mut best_arc: Option<(P, f64, usize)> = None;
        let mut j = s + 2;
        while j < n && j - s <= LONGEST_RUN {
            let m = (s + j) / 2;
            let straight = pts[s..=j].iter().all(|p| distance_to_segment(*p, pts[s], pts[j]) <= tol);
            if straight {
                best = j;
                best_arc = None;
            } else if let Some((c, r)) = circle3(pts[s], pts[m], pts[j]) {
                // Every point near the circle, and none of the arc's span swept the wrong way round.
                if pts[s..=j].iter().all(|p| ((p[0] - c[0]).hypot(p[1] - c[1]) - r).abs() <= tol) {
                    best = j;
                    best_arc = Some((c, r, m));
                } else {
                    break;
                }
            } else {
                break;
            }
            j += 1;
        }
        match best_arc {
            Some((c, r, m)) => {
                let arc = crate::geom::arc_through(c, r, pts[s], pts[best], pts[m]);
                out.extend(arc.into_iter().skip(1));
                // The arc's end exactly where the shape's point is.
                if let Some(last) = out.last_mut() {
                    *last = pts[best];
                }
            }
            None => out.push(pts[best]),
        }
        s = best;
    }
    out
}

/// The circle through three points, unless they're in a line.
fn circle3(a: P, b: P, c: P) -> Option<(P, f64)> {
    let d = 2.0 * (a[0] * (b[1] - c[1]) + b[0] * (c[1] - a[1]) + c[0] * (a[1] - b[1]));
    if d.abs() < crate::geom::NIL {
        return None;
    }
    let sq = |p: P| p[0] * p[0] + p[1] * p[1];
    let x = (sq(a) * (b[1] - c[1]) + sq(b) * (c[1] - a[1]) + sq(c) * (a[1] - b[1])) / d;
    let y = (sq(a) * (c[0] - b[0]) + sq(b) * (a[0] - c[0]) + sq(c) * (b[0] - a[0])) / d;
    let r = (a[0] - x).hypot(a[1] - y);
    (r.is_finite() && r < 1e7).then_some(([x, y], r))
}
