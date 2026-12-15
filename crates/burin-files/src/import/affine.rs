//! Moving, turning and scaling a drawing's points by six numbers, as drawing files give them.

use burin_geometry::geom::P;

/// [a b c d e f]: x' = a x + c y + e, y' = b x + d y + f.
pub(crate) type Affine = [f64; 6];

/// What leaves every point where it is.
pub(crate) const SAME_PLACE: Affine = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// Where `m` takes `p`.
pub(crate) fn apply(m: &Affine, p: P) -> P {
    [m[0] * p[0] + m[2] * p[1] + m[4], m[1] * p[0] + m[3] * p[1] + m[5]]
}

/// What `m` makes of a step `v`, without moving it.
pub(crate) fn turn(m: &Affine, v: P) -> P {
    [m[0] * v[0] + m[2] * v[1], m[1] * v[0] + m[3] * v[1]]
}

/// `inner` then `outer`.
pub(crate) fn then(inner: &Affine, outer: &Affine) -> Affine {
    [
        outer[0] * inner[0] + outer[2] * inner[1],
        outer[1] * inner[0] + outer[3] * inner[1],
        outer[0] * inner[2] + outer[2] * inner[3],
        outer[1] * inner[2] + outer[3] * inner[3],
        outer[0] * inner[4] + outer[2] * inner[5] + outer[4],
        outer[1] * inner[4] + outer[3] * inner[5] + outer[5],
    ]
}

/// Whether `m` turns the drawing over, as a mirror does.
pub(crate) fn mirrors(m: &Affine) -> bool {
    m[0] * m[3] - m[1] * m[2] < 0.0
}

/// Roughly how much it enlarges.
pub(crate) fn enlarging(m: &Affine) -> f64 {
    (m[0] * m[3] - m[1] * m[2]).abs().sqrt().max(burin_geometry::geom::SAME)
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
