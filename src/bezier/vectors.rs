//! Sums on points taken as vectors, for the curve code.

use crate::geom::P;

pub(super) fn add(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1]]
}
pub(super) fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}
pub(super) fn mul(a: P, k: f64) -> P {
    [a[0] * k, a[1] * k]
}
pub(super) fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
pub(super) fn len(a: P) -> f64 {
    a[0].hypot(a[1])
}
pub(super) fn unit(a: P) -> P {
    let l = len(a);
    if l > crate::geom::NIL {
        mul(a, 1.0 / l)
    } else {
        [0.0, 0.0]
    }
}
