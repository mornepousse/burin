//! Whether the cutter can cut the pieces a model makes.

use super::common::Common;
use super::piece::Piece;
use super::problem::MakerProblem;
use crate::geom::regions::shrunk;
use crate::geom::{signed_area, P};

/// How finely the round corners of a shrunk outline are drawn, as a share of their radius: only
/// whether anything is left matters here.
const ARC_STEP: f64 = 0.5;

/// How many halvings the estimate of a too narrow width takes: to a thousandth of the cutter.
const HALVINGS: usize = 10;

/// Refuses a cut-out or a pocket the cutter doesn't fit in: shrunk by the cutter's radius, nothing
/// of it is left. A drilled hole is made with a drill of its own diameter, so it is never refused.
pub fn machinable(pieces: &[Piece], common: &Common) -> Result<(), MakerProblem> {
    let radius = common.cutter() / 2.0;
    if radius.is_nan() || radius <= 0.0 {
        return Ok(());
    }
    for piece in pieces {
        let cuts = piece.cuts().iter().map(|cut| ("A cut-out", cut));
        let pockets = piece.pockets().iter().map(|(pocket, _)| ("A pocket", pocket));
        for (what, inner) in cuts.chain(pockets) {
            if !has_room(inner, radius) {
                return Err(MakerProblem::NarrowerThanCutter { what, width: 2.0 * deepest_inset(inner, radius) });
            }
        }
    }
    Ok(())
}

/// Whether something of the outline is left once shrunk by `inset`.
fn has_room(outline: &[P], inset: f64) -> bool {
    !shrunk(&[outline.to_vec()], inset, ARC_STEP).is_empty()
}

/// About the deepest the outline can be shrunk, below `most`, leaving something: half the width of
/// its widest part.
fn deepest_inset(outline: &[P], most: f64) -> f64 {
    let (mut fits, mut too_far) = (0.0, most);
    for _ in 0..HALVINGS {
        let half_way = (fits + too_far) / 2.0;
        if has_room(outline, half_way) {
            fits = half_way;
        } else {
            too_far = half_way;
        }
    }
    fits
}

/// Refuses pieces that are no pieces: an outline of fewer than three points, with a point that is not a number, or
/// turning clockwise or flat, as when sizes so small leave nothing to cut. A model says why when it knows; this is for
/// the sizes it has no sentence for.
pub fn sound(pieces: &[Piece]) -> Result<(), MakerProblem> {
    let loops_are_sound = |piece: &Piece| {
        let cuts = piece.cuts().iter().map(Vec::as_slice);
        let pockets = piece.pockets().iter().map(|(pocket, _)| pocket.as_slice());
        cuts.chain(pockets).all(|points| points.len() >= 3 && points.iter().all(|p| p.iter().all(|v| v.is_finite())))
    };
    let outline_is_sound =
        |outline: &[P]| outline.len() >= 3 && outline.iter().all(|p| p.iter().all(|v| v.is_finite())) && signed_area(outline) > 0.0;
    if pieces.iter().all(|piece| outline_is_sound(piece.outline()) && loops_are_sound(piece)) {
        Ok(())
    } else {
        Err(MakerProblem::NoRoom { what: "These sizes leave no room for the pieces: make them larger." })
    }
}
