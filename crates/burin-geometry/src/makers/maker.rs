//! One model of the catalogue.

use super::assembly::Assembly;
use super::checks::{machinable, sound};
use super::common::Common;
use super::family::Family;
use super::piece::Piece;
use super::problem::MakerProblem;
use super::screws::outlines_clear;
use super::setting::Setting;
use super::split::split_long_pieces;
use super::stackable::slots_clear;
use super::values::Values;

/// How a model's pieces are joined, which says what the Assembly options can do to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Joints {
    /// Not jointed with fingers: tabs through slots, half-laps, or one flat plate.
    None,
    /// Jointed with fingers: screws, bolts and the width of the fingers apply.
    Fingers,
    /// Jointed with fingers, and with walls that take a handle.
    FingersAndHandles,
}

impl Joints {
    /// Whether the pieces are jointed with fingers.
    pub fn has_fingers(self) -> bool {
        self != Joints::None
    }

    /// Whether some wall takes a handle.
    pub fn has_handles(self) -> bool {
        self == Joints::FingersAndHandles
    }
}

/// One model of the catalogue: a row of a table, written as data. Its name, its sentence and its
/// settings' labels are English, translated where they are shown.
pub struct Maker {
    pub key: &'static str,
    pub family: Family,
    pub name: &'static str,
    pub about: &'static str,
    pub settings: &'static [Setting],
    pub joints: Joints,
    /// Whether the walls can take feet and recesses, so that an identical model sits on this one.
    pub stackable: bool,
    /// The Assembly the tab starts with the first time the model is chosen: glued for most, stacked with hand holes
    /// for the crate. A model's own settings never repeat an Assembly option.
    pub assembly: Assembly,
    pub build: fn(&Values, &Common) -> Result<Vec<Piece>, MakerProblem>,
}

impl Maker {
    /// The pieces for these values, refused when the cutter can't cut them: what the interface asks.
    pub fn pieces(&self, values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
        // Feet and recesses only where the model says it can stack.
        let assembly = common.assembly().with_stackable(common.assembly().stackable() && self.stackable);
        let common = &common.with_assembly(assembly);
        let built = (self.build)(values, common)?;
        sound(&built)?;
        let pieces = split_long_pieces(built, common)?;
        machinable(&pieces, common)?;
        outlines_clear(&pieces)?;
        slots_clear(&pieces, common)?;
        Ok(pieces)
    }
}
