//! The dark and light squares of a code.

/// Rows of squares, the top one first; a bar code has one row.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Cells {
    columns: usize,
    dark: Vec<bool>,
}

impl Cells {
    pub(super) fn new(columns: usize, rows: usize, dark: impl Fn(usize, usize) -> bool) -> Cells {
        Cells { columns, dark: (0..columns * rows).map(|k| dark(k % columns, k / columns)).collect() }
    }

    /// A bar code's bars: widths in modules, dark and light in turn.
    pub(super) fn from_widths(widths: &[u8]) -> Cells {
        let dark: Vec<bool> = widths.iter().enumerate().flat_map(|(k, w)| vec![k % 2 == 0; *w as usize]).collect();
        Cells { columns: dark.len(), dark }
    }

    pub(super) fn columns(&self) -> usize {
        self.columns
    }

    pub(super) fn rows(&self) -> usize {
        self.dark.len() / self.columns.max(1)
    }

    pub(super) fn is_dark(&self, column: usize, row: usize) -> bool {
        self.dark[row * self.columns + column]
    }

    /// One row out of so many, for codes drawn with the same row several times over.
    pub(super) fn every_row(&self, step: usize) -> Cells {
        Cells::new(self.columns, self.rows().div_ceil(step), |c, r| self.is_dark(c, r * step))
    }

    /// Only the rows at the top.
    pub(super) fn first_rows(&self, rows: usize) -> Cells {
        Cells::new(self.columns, rows.min(self.rows()), |c, r| self.is_dark(c, r))
    }

    /// With light squares added on the left, right, below and above.
    pub(super) fn padded(&self, [left, right, below, above]: [usize; 4]) -> Cells {
        let inside = |c: usize, r: usize| (left..left + self.columns).contains(&c) && (above..above + self.rows()).contains(&r);
        Cells::new(self.columns + left + right, self.rows() + below + above, |c, r| inside(c, r) && self.is_dark(c - left, r - above))
    }

    /// With another code's one row on its right, after a gap.
    pub(super) fn beside(&self, gap: usize, other: &Cells) -> Cells {
        let start = self.columns + gap;
        let dark = |c: usize| if c < start { c < self.columns && self.is_dark(c, 0) } else { other.is_dark(c - start, 0) };
        Cells::new(start + other.columns, 1, |c, _| dark(c))
    }

    /// Dark for light.
    pub(super) fn inverted(&self) -> Cells {
        Cells { columns: self.columns, dark: self.dark.iter().map(|d| !d).collect() }
    }
}
