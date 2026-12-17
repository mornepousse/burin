//! Round holes in a plate: cut with the cutter when it is smaller than they are, drilled when not.

use crate::geom::{circle, P};
use crate::makers::{Common, Piece};

/// How much wider than the cutter a hole must be to be cut round with it, in mm; a narrower one is
/// drilled.
const ROOM_TO_CUT: f64 = 0.1;

/// The piece with a hole at `at` of diameter `dia`.
pub(in crate::makers) fn with_hole(piece: Piece, at: P, dia: f64, common: &Common) -> Piece {
    if dia > common.cutter() + ROOM_TO_CUT {
        piece.with_cut(circle(at, dia / 2.0))
    } else {
        piece.with_drill(at, dia)
    }
}
