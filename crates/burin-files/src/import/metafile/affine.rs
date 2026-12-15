//! Moves that keep straight lines straight, as six numbers `[a, b, c, d, e, f]`: a point (x, y)
//! goes to (a·x + c·y + e, b·x + d·y + f).

use burin_geometry::geom::P;

/// Six numbers that move, turn, stretch or slant a point.
pub(super) type Affine = [f64; 6];

/// What leaves every point where it is.
pub(super) const SAME_PLACE: Affine = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// Where `m` puts the point `p`.
pub(super) fn apply(m: &Affine, p: P) -> P {
    [m[0] * p[0] + m[2] * p[1] + m[4], m[1] * p[0] + m[3] * p[1] + m[5]]
}

/// What `m` makes of a step `v`, without moving it.
pub(super) fn turn(m: &Affine, v: P) -> P {
    [m[0] * v[0] + m[2] * v[1], m[1] * v[0] + m[3] * v[1]]
}

/// `first`, then `second`.
pub(super) fn then(first: &Affine, second: &Affine) -> Affine {
    let [a, b, c, d, e, f] = *first;
    let [p, q, r, s, t, u] = *second;
    [a * p + b * r, a * q + b * s, c * p + d * r, c * q + d * s, e * p + f * r + t, e * q + f * s + u]
}

/// Whether `m` turns the drawing over, as a mirror does.
pub(super) fn mirrors(m: &Affine) -> bool {
    m[0] * m[3] - m[1] * m[2] < 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_are_done_in_order() {
        let double = [2.0, 0.0, 0.0, 2.0, 0.0, 0.0];
        let right = [1.0, 0.0, 0.0, 1.0, 5.0, 0.0];
        assert_eq!(apply(&then(&double, &right), [1.0, 1.0]), [7.0, 2.0]);
        assert_eq!(apply(&then(&right, &double), [1.0, 1.0]), [12.0, 2.0]);
        assert!(mirrors(&[1.0, 0.0, 0.0, -1.0, 0.0, 0.0]) && !mirrors(&double));
    }
}
