//! Where straight lines cross each other, and whether one passes through a box.

use super::{NIL, P};

/// How far past its own ends a line still counts as touching another, as a share of its length.
const TOUCH_OVERRUN: f64 = 1e-9;

/// Whether any part of a straight line lies in a box, even with both its ends outside.
pub fn segment_meets_box(a: P, b: P, lo: P, hi: P) -> bool {
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for axis in 0..2 {
        let d = b[axis] - a[axis];
        if d.abs() < NIL {
            if a[axis] < lo[axis] || a[axis] > hi[axis] {
                return false;
            }
            continue;
        }
        let (p, q) = ((lo[axis] - a[axis]) / d, (hi[axis] - a[axis]) / d);
        let (near, far) = if p < q { (p, q) } else { (q, p) };
        t0 = t0.max(near);
        t1 = t1.min(far);
        if t0 > t1 {
            return false;
        }
    }
    true
}

/// Where segment a-b is crossed by segment c-d, as a share of the way along a-b.
pub fn segment_cross(a: P, b: P, c: P, d: P) -> Option<f64> {
    let (rx, ry) = (b[0] - a[0], b[1] - a[1]);
    let (sx, sy) = (d[0] - c[0], d[1] - c[1]);
    let denom = rx * sy - ry * sx;
    if denom.abs() < NIL {
        return None;
    }
    let t = ((c[0] - a[0]) * sy - (c[1] - a[1]) * sx) / denom;
    let u = ((c[0] - a[0]) * ry - (c[1] - a[1]) * rx) / denom;
    // A line that only touches another (a T, an end on a line) counts, within a hair.
    ((-TOUCH_OVERRUN..=1.0 + TOUCH_OVERRUN).contains(&t) && (-TOUCH_OVERRUN..=1.0 + TOUCH_OVERRUN).contains(&u))
        .then_some(t.clamp(0.0, 1.0))
}
