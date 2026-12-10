//! Where a line turns sharply.

use crate::geom::P;

/// Where a line turns sharply: the indexes of points where its way changes by more than
/// `most_degrees`, judged over a stretch of `reach` either side, so a traced picture's tiny steps
/// don't count. Of several within that stretch, the one turning most stands for them.
pub(crate) fn sharp_corners(pts: &[P], closed: bool, reach: f64, most_degrees: f64) -> Vec<usize> {
    let turns: Vec<f64> = (0..pts.len()).map(|i| turn_at(pts, closed, i, reach)).collect();
    let mut sharp: Vec<usize> = (0..pts.len()).filter(|i| turns[*i] > most_degrees).collect();
    sharp.sort_by(|a, b| turns[*b].total_cmp(&turns[*a]).then(a.cmp(b)));
    let mut out: Vec<usize> = Vec::new();
    for i in sharp {
        if out.iter().all(|k| (pts[i][0] - pts[*k][0]).hypot(pts[i][1] - pts[*k][1]) >= reach.max(crate::geom::SAME)) {
            out.push(i);
        }
    }
    out.sort_unstable();
    out
}

/// How far the line turns at point `i`, in degrees: between where it was `reach` before and where
/// it is `reach` after. None at the ends of an open line.
pub(super) fn turn_at(pts: &[P], closed: bool, i: usize, reach: f64) -> f64 {
    let (Some(a), Some(b)) = (point_away(pts, closed, i, reach, false), point_away(pts, closed, i, reach, true)) else { return 0.0 };
    let c = pts[i];
    let (u, w) = ([c[0] - a[0], c[1] - a[1]], [b[0] - c[0], b[1] - c[1]]);
    (u[0] * w[1] - u[1] * w[0]).atan2(u[0] * w[0] + u[1] * w[1]).abs().to_degrees()
}

/// The first point at least `reach` away from point `i`, going on along the line or back.
fn point_away(pts: &[P], closed: bool, i: usize, reach: f64, on: bool) -> Option<P> {
    let n = pts.len();
    let mut k = i;
    for _ in 0..n {
        k = match (on, k) {
            (true, k) if k + 1 < n => k + 1,
            (false, k) if k > 0 => k - 1,
            _ if !closed => return None,
            (true, _) => 0,
            (false, _) => n - 1,
        };
        if (pts[k][0] - pts[i][0]).hypot(pts[k][1] - pts[i][1]) >= reach.max(crate::geom::SAME) {
            return Some(pts[k]);
        }
    }
    None
}
