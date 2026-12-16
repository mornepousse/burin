//! What holds for every model: the board, the cutter, the play of the joints and how the pieces are put together.

use super::assembly::Assembly;
use crate::boxes::edge::relief_radius;
use crate::boxes::nut::TSlot;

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
    /// A glued assembly of a board of this thickness, with this cutter and play.
    pub fn new(thickness: f64, cutter: f64, play: f64) -> Common {
        Common { thickness, cutter, play, assembly: Assembly::glued() }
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

    /// The radius of the relief cut at an inside corner for this cutter.
    pub fn relief(&self) -> f64 {
        relief_radius(self.cutter)
    }

    /// The T-shaped slot each nut goes in, in the middle of every gap, when there are bolts and nuts.
    pub(super) fn nut_slot(&self) -> Option<TSlot> {
        let (bolt, nut) = (self.assembly.screws()?, self.assembly.nut()?);
        Some(TSlot::new(&nut, bolt, self.thickness, self.play.max(0.0)))
    }
}
