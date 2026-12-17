//! Slots cut through a board for another piece's tabs to go through.

use crate::boxes::outline::finished;
use crate::geom::P;
use crate::makers::{Common, Piece};

/// The outline of a slot with this centre and size, every corner cleared by a relief of radius
/// `relief` so the cutter leaves room for the tab's square corners.
pub(in crate::makers) fn slot(centre: P, size: [f64; 2], relief: f64) -> Vec<P> {
    let (hw, hh) = (size[0] / 2.0, size[1] / 2.0);
    // Clockwise, so each corner of the hole is an inside corner of the board.
    let corners = [
        [centre[0] - hw, centre[1] - hh],
        [centre[0] - hw, centre[1] + hh],
        [centre[0] + hw, centre[1] + hh],
        [centre[0] + hw, centre[1] - hh],
    ];
    finished(&corners, relief)
}

/// A slot for each board standing across a piece, one at each of `places` along it, the board's tab going
/// from `span[0]` to `span[1]` across it: as wide as a board with the play, as long as the tab with it.
pub(in crate::makers) fn slots_along(places: &[f64], span: [f64; 2], common: &Common) -> Vec<Vec<P>> {
    let size = [common.thickness() + common.play(), span[1] - span[0] + common.play()];
    places.iter().map(|at| slot([*at, (span[0] + span[1]) / 2.0], size, common.relief())).collect()
}

/// What adds these cuts to a piece.
pub(in crate::makers) fn with_cuts(cuts: Vec<Vec<P>>) -> impl Fn(Piece) -> Piece {
    move |piece| cuts.iter().fold(piece, |piece, cut| piece.with_cut(cut.clone()))
}

/// A slot for each plate standing level inside a piece, centred at `centre` along it and as long as
/// the plate's tab with the play, as wide as the board with it; each plate's underside at one of `levels`.
pub(in crate::makers) fn slots_at_levels(centre: f64, length: f64, levels: &[f64], common: &Common) -> Vec<Vec<P>> {
    let t = common.thickness();
    let size = [length + common.play(), t + common.play()];
    levels.iter().map(|level| slot([centre, level + t / 2.0], size, common.relief())).collect()
}
