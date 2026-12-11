//! What a code is made of, before it has a size.

use super::cells::Cells;

/// How tall a row of squares is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum RowHeight {
    /// In modules: the same whatever the height asked for.
    Modules(f64),
    /// A share of the height asked for the bars.
    Share(f64),
}

/// The dark parts of a code.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Drawing {
    /// Squares or bars, with the height of each row, the top one first.
    Rows(Cells, Vec<RowHeight>),
    /// A round dot in the middle of each dark square.
    Dots(Cells),
    /// MaxiCode: rows of hexagons, every other one half a hexagon to the right, round three rings.
    Hexagons(Cells),
}

impl Drawing {
    /// Squares as tall as they are wide.
    pub(super) fn squares(cells: Cells) -> Drawing {
        Drawing::even_rows(cells, 1.0)
    }

    /// Rows all `modules` tall.
    pub(super) fn even_rows(cells: Cells, modules: f64) -> Drawing {
        let heights = vec![RowHeight::Modules(modules); cells.rows()];
        Drawing::Rows(cells, heights)
    }

    /// Bars, from what they are the whole length of.
    pub(super) fn bars(cells: Cells) -> Drawing {
        Drawing::Rows(cells, vec![RowHeight::Share(1.0)])
    }

    /// Bars, from their widths and those of the gaps between them, in modules.
    pub(super) fn from_widths(widths: &[u8]) -> Drawing {
        Drawing::bars(Cells::from_widths(widths))
    }

    pub(super) fn cells(&self) -> &Cells {
        match self {
            Drawing::Rows(cells, _) | Drawing::Dots(cells) | Drawing::Hexagons(cells) => cells,
        }
    }
}
