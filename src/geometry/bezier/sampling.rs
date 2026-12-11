//! The lines a curve draws: points close along each of its pieces.

use super::vectors::{len, sub};
use super::Anchor;
use crate::geometry::geom::P;

/// A point on the cubic from `p` to `q` with controls `c1`, `c2`.
pub(crate) fn at(p: P, c1: P, c2: P, q: P, t: f64) -> P {
    let s = 1.0 - t;
    let (a, b, c, d) = (s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t);
    [a * p[0] + b * c1[0] + c * c2[0] + d * q[0], a * p[1] + b * c1[1] + c * c2[1] + d * q[1]]
}

/// How many steps a cubic curve is drawn in: more the more it bends, and enough that each strays
/// no more than `sag` from the curve (`geom::arc_sag` of the job's unit; steps of 1/n stray at most 3/4 × the larger second
/// difference of its points / n²; on the foot supports a 110 mm gentle side in the old 64 steps
/// missed the curve by 0.06 mm).
pub(crate) fn steps_within(a: P, c1: P, c2: P, b: P, sag: f64) -> usize {
    let span = (a[0] - c1[0]).hypot(a[1] - c1[1]) + (c1[0] - c2[0]).hypot(c1[1] - c2[1]) + (c2[0] - b[0]).hypot(c2[1] - b[1]);
    let chord = (a[0] - b[0]).hypot(a[1] - b[1]);
    let second =
        (a[0] - 2.0 * c1[0] + c2[0]).hypot(a[1] - 2.0 * c1[1] + c2[1]).max((c1[0] - 2.0 * c2[0] + b[0]).hypot(c1[1] - 2.0 * c2[1] + b[1]));
    let by_sag = (0.75 * second / sag).sqrt().ceil() as usize;
    (((span - chord).max(0.0) * 8.0).sqrt().ceil() as usize).min(58).saturating_add(6).max(by_sag).min(4096)
}

/// The lines the curve draws: points close along each piece.
pub fn sample(anchors: &[Anchor], closed: bool) -> Vec<P> {
    let n = anchors.len();
    if n == 0 {
        return Vec::new();
    }
    let mut out = vec![anchors[0].at];
    let pieces = if closed { n } else { n - 1 };
    for i in 0..pieces {
        let (a, b) = (anchors[i], anchors[(i + 1) % n]);
        // More points on a longer, more bent piece.
        let span = len(sub(a.on, a.at)) + len(sub(b.back, a.on)) + len(sub(b.at, b.back));
        let chord = len(sub(b.at, a.at));
        let steps = if span - chord < crate::geometry::geom::ROUNDING * span.max(1.0) {
            1
        } else {
            ((span / chord.max(crate::geometry::geom::SAME)).sqrt() * 16.0).clamp(8.0, 64.0) as usize
        };
        for k in 1..=steps {
            out.push(at(a.at, a.on, b.back, b.at, k as f64 / steps as f64));
        }
    }
    if closed && out.len() > 1 {
        out.pop();
    }
    out
}
