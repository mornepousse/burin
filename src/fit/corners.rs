//! Where a line turns sharply.

use crate::geom::P;

/// Where a line turns sharply: the indexes of points where its way changes by more than
/// `most_degrees`, judged over a stretch a little longer than the tolerance either side, so a
/// traced picture's tiny steps don't count.
pub(crate) fn sharp_corners(pts: &[P], closed: bool, tol: f64, most_degrees: f64) -> Vec<usize> {
    let n = pts.len();
    let reach = (tol * 3.0).max(crate::geom::SAME);
    let step_back = |i: usize| -> Option<P> {
        let mut k = i;
        for _ in 0..n {
            k = if k == 0 {
                if closed {
                    n - 1
                } else {
                    return None;
                }
            } else {
                k - 1
            };
            if (pts[k][0] - pts[i][0]).hypot(pts[k][1] - pts[i][1]) >= reach {
                return Some(pts[k]);
            }
        }
        None
    };
    let step_on = |i: usize| -> Option<P> {
        let mut k = i;
        for _ in 0..n {
            k = if k + 1 == n {
                if closed {
                    0
                } else {
                    return None;
                }
            } else {
                k + 1
            };
            if (pts[k][0] - pts[i][0]).hypot(pts[k][1] - pts[i][1]) >= reach {
                return Some(pts[k]);
            }
        }
        None
    };
    let mut out = Vec::new();
    for (i, &c) in pts.iter().enumerate() {
        let (Some(a), Some(b)) = (step_back(i), step_on(i)) else { continue };
        let (u, w) = ([c[0] - a[0], c[1] - a[1]], [b[0] - c[0], b[1] - c[1]]);
        let turn = (u[0] * w[1] - u[1] * w[0]).atan2(u[0] * w[0] + u[1] * w[1]).abs().to_degrees();
        if turn > most_degrees {
            out.push(i);
        }
    }
    // One point per corner: of neighbours all counted, the one turning most stands.
    out.dedup_by(|b, a| *b == *a + 1);
    out
}
