//! Points, heights and corners as whole numbers, to find the same place again.

use crate::geometry::geom::P;

/// A point of the drawing as whole steps of the snap grid, to find the same point again.
pub(super) type PointKey = (i64, i64);
/// A corner of the solid as whole steps of the snap grid, to find the same corner again.
pub(super) type CornerKey = [i64; 3];
/// An edge between two vertices, on a face, with the vertex beyond it when there is one.
pub(super) type EdgeKey = (CornerKey, CornerKey, usize, Option<CornerKey>);

pub(super) fn k2(p: P) -> PointKey {
    ((p[0] * 1e6).round() as i64, (p[1] * 1e6).round() as i64)
}
pub(super) fn kz(z: f64) -> i64 {
    (z * 1e6).round() as i64
}
pub(super) fn k3(p: [f64; 3]) -> CornerKey {
    p.map(|v| (v * 1e6).round() as i64)
}
pub(super) fn edge_key(a: PointKey, b: PointKey) -> (PointKey, PointKey) {
    if a < b {
        (a, b)
    } else {
        (b, a)
    }
}
