//! A row of identical boards standing out of a back board, evenly spaced: the hooks of a key holder or a coat rack.

use super::back::{level, Back, SIDE};
use super::hanging::Hanging;
use super::rib::Rib;
use crate::makers::{Common, MakerProblem, Piece};

/// The least wood left between two slots of the back, in mm.
const WEB: f64 = 6.0;

/// The back board with `count` of `rib` standing out of it, `pitch` apart from middle to middle, and the
/// rib made that many times. Refused when they are too near each other, or the hanging holes don't fit.
pub(super) fn ribs_in_a_row(rib: &Rib, count: usize, pitch: f64, hanging: &Hanging, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let slot_width = common.thickness() + common.play();
    if pitch < slot_width + WEB {
        return Err(MakerProblem::NoRoom { what: "The hooks are too near each other" });
    }
    let width = (count - 1) as f64 * pitch + slot_width + 2.0 * SIDE;
    let slots: Vec<_> = (0..count).map(|k| rib.slot_in_back(SIDE + slot_width / 2.0 + k as f64 * pitch, level(0.0), common)).collect();
    let back = Back::new(width, rib.height()).with_cuts(slots).piece(hanging, common)?;
    Ok(vec![back, rib.piece(common).copies(count)])
}
