//! One model of the catalogue.

use super::checks::machinable;
use super::common::Common;
use super::family::Family;
use super::piece::Piece;
use super::problem::MakerProblem;
use super::setting::Setting;
use super::values::Values;

/// One model of the catalogue: a row of a table, written as data. Its name, its sentence and its
/// settings' labels are English, translated where they are shown.
pub struct Maker {
    pub key: &'static str,
    pub family: Family,
    pub name: &'static str,
    pub about: &'static str,
    pub settings: &'static [Setting],
    pub build: fn(&Values, &Common) -> Result<Vec<Piece>, MakerProblem>,
}

impl Maker {
    /// The pieces for these values, refused when the cutter can't cut them: what the interface asks.
    pub fn pieces(&self, values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
        let pieces = (self.build)(values, common)?;
        machinable(&pieces, common)?;
        Ok(pieces)
    }
}
