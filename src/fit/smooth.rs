//! A shape made smooth: a curve through the points that matter.

use super::lines::simplified;
use crate::geom::{Path, P};

/// The same shape, smooth, kept within about `tol` of where it was.
pub(super) fn fitted(path: &Path, tol: f64) -> Path {
    let mut pts = path.pts.clone();
    if path.closed && pts.len() > 3 && pts.first() == pts.last() {
        pts.pop();
    }
    if pts.len() < 4 {
        return path.clone();
    }
    let kept = if path.closed {
        // Split the loop at its first point so both ends stay put, then join it up again.
        let mut open = pts.clone();
        open.push(pts[0]);
        let mut k = simplified(&open, tol);
        k.pop();
        k
    } else {
        simplified(&pts, tol)
    };
    let pts = spline(&kept, path.closed, 8);
    Path { pts, closed: path.closed }
}

/// A Catmull-Rom curve through the points, `per` points to each span, round a loop if `closed`.
pub(super) fn spline(pts: &[P], closed: bool, per: usize) -> Vec<P> {
    let n = pts.len();
    if n < 3 {
        return pts.to_vec();
    }
    let at = |i: isize| if closed { pts[i.rem_euclid(n as isize) as usize] } else { pts[i.clamp(0, n as isize - 1) as usize] };
    let spans = if closed { n } else { n - 1 };
    let mut out = Vec::with_capacity(spans * per + 1);
    for i in 0..spans as isize {
        let (p0, p1, p2, p3) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        for s in 0..per {
            let t = s as f64 / per as f64;
            let f = |k: usize| {
                0.5 * (2.0 * p1[k]
                    + (p2[k] - p0[k]) * t
                    + (2.0 * p0[k] - 5.0 * p1[k] + 4.0 * p2[k] - p3[k]) * t * t
                    + (3.0 * p1[k] - p0[k] - 3.0 * p2[k] + p3[k]) * t * t * t)
            };
            out.push([f(0), f(1)]);
        }
    }
    if !closed {
        out.push(pts[n - 1]);
    }
    out
}
