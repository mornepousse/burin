//! Sums on points taken as vectors, for the curve code.

use crate::geometry::geom::P;

pub(crate) fn add(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1]]
}
pub(crate) fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}
pub(crate) fn mul(a: P, k: f64) -> P {
    [a[0] * k, a[1] * k]
}
pub(crate) fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
pub(crate) fn len(a: P) -> f64 {
    a[0].hypot(a[1])
}
pub(crate) fn unit(a: P) -> P {
    let l = len(a);
    if l > crate::geometry::geom::NIL {
        mul(a, 1.0 / l)
    } else {
        [0.0, 0.0]
    }
}
