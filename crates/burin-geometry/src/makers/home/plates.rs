//! Flat plates with openings: the rectangle a plate is cut from, and a rectangular window in it.

use crate::geom::P;
use crate::makers::storage::slot::slot;
use crate::makers::{Common, Piece};

/// The outline of a plate `width` wide and `height` tall, from the origin, anticlockwise.
pub(super) fn rectangle(width: f64, height: f64) -> Vec<P> {
    vec![[0.0, 0.0], [width, 0.0], [width, height], [0.0, height]]
}

/// The plate with a rectangular opening of this size through it, its middle at `centre`, every corner
/// cleared so a square thing goes in.
pub(super) fn with_window(plate: Piece, centre: P, size: [f64; 2], common: &Common) -> Piece {
    plate.with_cut(slot(centre, size, common.relief()))
}
