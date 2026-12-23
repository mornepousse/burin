//! Pieces jointed with fingers, as the box edges make them: a piece traced from its four edges, and
//! the checks that the board leaves room for the fingers and the cutter goes into every gap.

use super::common::Common;
use super::piece::Piece;
use super::problem::MakerProblem;
use super::screws;
use crate::boxes::edge::{odd, Edge};
use crate::boxes::outline::{traced, traced_trimmed};
use crate::boxes::BoxSpec;
use crate::geom::P;
use std::f64::consts::FRAC_1_SQRT_2;

/// The piece whose four edges, bottom, right, top and left (anticlockwise), are `edges`: their
/// fingers with the common play, every inside corner cleared for the cutter. With screws, a hole in each of its
/// fingers, and with bolts a slot for the nut in the middle of each of its gaps.
pub(super) fn jointed(name: &'static str, edges: &[Edge; 4], common: &Common) -> Piece {
    let slot = common.nut_slot();
    screws::screwed(Piece::new(name, traced(edges, common.play(), common.relief(), slot.as_ref())), edges, common)
}

/// The same piece with `trim` taken to its outline before its corners are cleared: its top cut slanted, or in stairs.
pub(super) fn jointed_trimmed(name: &'static str, edges: &[Edge; 4], common: &Common, trim: impl FnOnce(&[P]) -> Vec<P>) -> Piece {
    let slot = common.nut_slot();
    screws::screwed(Piece::new(name, traced_trimmed(edges, common.play(), common.relief(), slot.as_ref(), trim)), edges, common)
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

/// The narrowest a finger or a gap may be, in mm: the cutter's, and what two reliefs, one in each of its
/// corners, leave between them (nothing, when the corners are left sharp). A dog-bone circle reaches its radius
/// and a little more, 1/√2 of it, into the finger, so two on the two sides of one finger overlap when it is
/// narrower than twice that.
pub(super) fn narrowest_finger(common: &Common) -> f64 {
    (2.0 * common.relief() * (1.0 + FRAC_1_SQRT_2)).max(common.cutter())
}

/// The edge of `length` between boards cut into as many fingers as asked, or fewer, odd, when the fingers or
/// their gaps would be narrower than [`narrowest_finger`]. Refused when even three won't do. When the assembly asks
/// for a finger width, the count is that which makes them as near it as can be, whatever the model wanted.
pub(super) fn fingered(length: f64, common: &Common, wanted: usize) -> Result<Edge, MakerProblem> {
    let (t, narrowest) = (common.thickness(), narrowest_finger(common));
    let wanted = match common.assembly().finger_width() {
        Some(width) => BoxSpec::fingers_near(length, t, width),
        None => wanted,
    };
    let mut count = odd(wanted);
    loop {
        let edge = Edge::counted(length, t, count);
        if edge.finger(common.play()).min(edge.gap(common.play())) >= narrowest {
            return Ok(edge);
        }
        if count <= FEWEST_FINGERS {
            return Err(MakerProblem::NoRoom { what: "Too short for fingers the cutter can cut" });
        }
        count -= 2;
    }
}

/// The fewest fingers an edge has.
const FEWEST_FINGERS: usize = 3;

/// Refuses fingers whose gaps or fingers, with the play, are narrower than the cutter can cut, and screws, bolts
/// and nuts that don't fit them. Pass the edge of every jointed direction: one left out is not checked, and
/// nothing says so.
pub(super) fn gaps_fit(edges: &[Edge], common: &Common) -> Result<(), MakerProblem> {
    let narrowest = edges.iter().map(|e| e.gap(common.play()).min(e.finger(common.play()))).fold(f64::MAX, f64::min);
    if narrowest < narrowest_finger(common) {
        return Err(MakerProblem::NarrowerThanCutter { what: "A gap between fingers", width: narrowest });
    }
    screws::fit(edges, common)
}
