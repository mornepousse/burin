//! The small types of the Make tab.

use crate::geom::Path;
use crate::makers::{Common, MakerProblem, Piece, Values};
use crate::ui::icons::Icon;

/// What the Make tab has just put on the sheet asks next: a profile that cuts the pieces out, when
/// `profile`, of a board `thickness` thick with an end mill `cutter` wide, in the job's unit.
pub(in crate::ui) struct Placed {
    pub profile: bool,
    pub thickness: f64,
    pub cutter: f64,
}

/// The pieces a model made, or why it couldn't, and what from: worked out again only when the
/// model, its values or the board, cutter and play change.
pub(super) struct Made {
    pub key: &'static str,
    pub values: Values,
    pub common: Common,
    pub pieces: Result<Vec<Piece>, MakerProblem>,
    /// The pieces drawn as lines, for the preview; none when they can't be made.
    pub lines: Vec<Path>,
}

/// What a tile shows: a model's pieces, an icon, or nothing yet.
#[derive(Clone, Copy)]
pub(super) enum Picture<'a> {
    Lines(&'a [Path]),
    Icon(Icon),
    Empty,
}
