//! The board against the wall: a rectangle with slots for the tabs of what stands out of it, and the
//! hanging holes at its top.

use super::hanging::{Hanging, BOTTOM_MARGIN, TOP_BAND};
use crate::geom::P;
use crate::makers::{Common, MakerProblem, Piece};

/// How much board is left between the side of a back and the slot nearest to it, in mm.
pub(super) const SIDE: f64 = 25.0;

/// The place on the board, from its bottom edge, of a height measured from the bottom of what it holds.
pub(super) fn level(height: f64) -> f64 {
    BOTTOM_MARGIN + height
}

/// A back board: how wide it is, how tall what it holds is, and the slots cut in it.
pub(super) struct Back {
    name: &'static str,
    width: f64,
    content: f64,
    cuts: Vec<Vec<P>>,
}

impl Back {
    /// A board called "Back", `width` wide, with room for `content` mm of what it holds.
    pub(super) fn new(width: f64, content: f64) -> Back {
        Back { name: "Back", width, content, cuts: Vec::new() }
    }

    /// The same board with another name.
    pub(super) fn named(self, name: &'static str) -> Back {
        Back { name, ..self }
    }

    /// The same board with these slots, as outlines.
    pub(super) fn with_cuts(mut self, cuts: Vec<Vec<P>>) -> Back {
        self.cuts.extend(cuts);
        self
    }

    /// How tall the board is: a margin under what it holds and a band above it for the screws.
    pub(super) fn height(&self) -> f64 {
        BOTTOM_MARGIN + self.content + TOP_BAND
    }

    /// The piece, with its slots and its hanging holes; refused when the holes don't fit.
    pub(super) fn piece(self, hanging: &Hanging, common: &Common) -> Result<Piece, MakerProblem> {
        let (w, h) = (self.width, self.height());
        let plain = Piece::new(self.name, vec![[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]]);
        let cut = self.cuts.into_iter().fold(plain, |piece, cut| piece.with_cut(cut));
        hanging.on_back(cut, [w, h], 0.0, common)
    }
}
