//! Pieces jointed with fingers, as the box edges make them: a piece traced from its four edges, and
//! the checks that the board leaves room for the fingers and the cutter goes into every gap.

use super::common::Common;
use super::piece::Piece;
use super::problem::MakerProblem;
use crate::boxes::edge::Edge;
use crate::boxes::outline::{traced, traced_trimmed};
use crate::geom::P;

/// The piece whose four edges, bottom, right, top and left (anticlockwise), are `edges`: their
/// fingers with the common play, every inside corner cleared for the cutter.
pub(super) fn jointed(name: &'static str, edges: &[Edge; 4], common: &Common) -> Piece {
    Piece::new(name, traced(edges, common.play(), common.relief()))
}

/// The same piece with `trim` taken to its outline before its corners are cleared: its top cut slanted, or in stairs.
pub(super) fn jointed_trimmed(name: &'static str, edges: &[Edge; 4], common: &Common, trim: impl FnOnce(&[P]) -> Vec<P>) -> Piece {
    Piece::new(name, traced_trimmed(edges, common.play(), common.relief(), trim))
}

/// Refuses lengths jointed with fingers that are no longer than the board is thick twice over: the
/// corners would take the whole of them. Refuses a board with no thickness.
pub(super) fn board_fits(lengths: &[f64], common: &Common) -> Result<(), MakerProblem> {
    let t = common.thickness();
    if t.is_nan() || t <= 0.0 {
        return Err(MakerProblem::NoRoom { what: "The board needs a thickness" });
    }
    if lengths.iter().any(|l| l.is_nan() || *l <= 2.0 * t) {
        return Err(MakerProblem::NoRoom { what: "Too small for the board's thickness" });
    }
    Ok(())
}

/// Refuses fingers whose gaps, with the play, are narrower than the cutter. Pass the edge of every
/// jointed direction: one left out is not checked, and nothing says so.
pub(super) fn gaps_fit(edges: &[Edge], common: &Common) -> Result<(), MakerProblem> {
    let narrowest = edges.iter().map(|e| e.gap(common.play())).fold(f64::MAX, f64::min);
    if narrowest < common.cutter() {
        return Err(MakerProblem::NarrowerThanCutter { what: "A gap between fingers", width: narrowest });
    }
    Ok(())
}
