//! Moving, turning and scaling a drawing's points by six numbers, as drawing files give them.

use burin_geometry::geom::P;

/// [a b c d e f]: x' = a x + c y + e, y' = b x + d y + f.
pub(crate) type Affine = [f64; 6];

/// Where `m` takes `p`.
pub(crate) fn apply(m: &Affine, p: P) -> P {
    [m[0] * p[0] + m[2] * p[1] + m[4], m[1] * p[0] + m[3] * p[1] + m[5]]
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

/// Roughly how much it enlarges.
pub(crate) fn enlarging(m: &Affine) -> f64 {
    (m[0] * m[3] - m[1] * m[2]).abs().sqrt().max(burin_geometry::geom::SAME)
}
