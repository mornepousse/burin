//! A line kept by the points that matter: those further than the tolerance from the straight way.

use crate::geometry::geom::P;

pub(super) fn distance_to_segment(p: P, a: P, b: P) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
}

/// Douglas and Peucker: only the points further than `tol` from the line kept.
pub(super) fn simplified(pts: &[P], tol: f64) -> Vec<P> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let mut keep = vec![false; pts.len()];
    keep[0] = true;
    keep[pts.len() - 1] = true;
    let mut spans = vec![(0, pts.len() - 1)];
    while let Some((a, b)) = spans.pop() {
        let far = (a + 1..b).map(|i| (i, distance_to_segment(pts[i], pts[a], pts[b]))).fold((0, 0.0), |m, x| if x.1 > m.1 { x } else { m });
        if far.1 > tol {
            keep[far.0] = true;
            spans.push((a, far.0));
            spans.push((far.0, b));
        }
    }
    pts.iter().zip(keep).filter(|(_, k)| *k).map(|(p, _)| *p).collect()
}
