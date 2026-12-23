//! What holds for every model: the board, the cutter, the play of the joints and how the pieces are put together.

use super::assembly::Assembly;
use crate::boxes::edge::relief_radius;
use crate::boxes::nut::TSlot;

/// The thinnest and the thickest board a model is made of, in mm.
pub const BOARD_MM: [f64; 2] = [1.0, 100.0];
/// The narrowest and the widest cutter, in mm: a cutter of nothing would clear no corner.
pub const CUTTER_MM: [f64; 2] = [0.5, 50.0];
/// The least and the most play left in the joints, in mm: less than none would make fingers wider than their gaps.
pub const PLAY_MM: [f64; 2] = [0.0, 2.0];

/// What holds for every model: the board's thickness, the cutter's diameter and the play left in
/// joints, in mm, and how the pieces are put together.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Common {
    thickness: f64,
    cutter: f64,
    play: f64,
    assembly: Assembly,
}

impl Common {
    /// A glued assembly of a board of this thickness, with this cutter and play, each brought within its range.
    pub fn new(thickness: f64, cutter: f64, play: f64) -> Common {
        Common {
            thickness: within(thickness, BOARD_MM),
            cutter: within(cutter, CUTTER_MM),
            play: within(play, PLAY_MM),
            assembly: Assembly::glued(),
        }
    }

    /// The same, put together as `assembly` says.
    pub fn with_assembly(self, assembly: Assembly) -> Common {
        Common { assembly, ..self }
    }

    pub fn thickness(&self) -> f64 {
        self.thickness
    }

    pub fn cutter(&self) -> f64 {
        self.cutter
    }

    pub fn play(&self) -> f64 {
        self.play
    }

    pub fn assembly(&self) -> &Assembly {
        &self.assembly
    }

    /// The radius of the relief cut at an inside corner for this cutter; none when the assembly leaves the corners
    /// sharp.
    pub fn relief(&self) -> f64 {
        if self.assembly.reliefs() {
            relief_radius(self.cutter)
        } else {
            0.0
        }
    }

    /// The T-shaped slot each nut goes in, in the middle of every gap, when there are bolts and nuts.
    pub(super) fn nut_slot(&self) -> Option<TSlot> {
        let (bolt, nut) = (self.assembly.screws()?, self.assembly.nut()?);
        Some(TSlot::new(&nut, bolt, self.thickness, self.play.max(0.0)))
    }
}

/// `v` brought within `[least, most]`; what is no number, the least.
pub fn within(v: f64, [least, most]: [f64; 2]) -> f64 {
    if v.is_nan() {
        least
    } else {
        v.clamp(least, most)
    }
}
