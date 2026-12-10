//! The lines a curve draws: points close along each of its pieces.

use super::vectors::{len, sub};
use super::Anchor;
use crate::geom::P;

/// A point on the cubic from `p` to `q` with controls `c1`, `c2`.
pub(crate) fn at(p: P, c1: P, c2: P, q: P, t: f64) -> P {
    let s = 1.0 - t;
    let (a, b, c, d) = (s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t);
    [a * p[0] + b * c1[0] + c * c2[0] + d * q[0], a * p[1] + b * c1[1] + c * c2[1] + d * q[1]]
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
        let steps = if span - chord < crate::geom::ROUNDING * span.max(1.0) {
            1
        } else {
            ((span / chord.max(crate::geom::SAME)).sqrt() * 16.0).clamp(8.0, 64.0) as usize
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
