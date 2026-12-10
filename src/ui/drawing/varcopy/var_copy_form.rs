//! The values of the open Copy with Variables window.

use super::copy_data::CopyData;
use crate::formula::read_data;

#[derive(Clone, Debug)]
pub(crate) struct VarCopyForm {
    /// The grid, as Copies in a grid lays it out: the shapes copied in its first place. With data,
    /// as many rows as its lines need.
    pub rows: usize,
    pub cols: usize,
    /// The spacing, across and up: the gap between copies, or (`use_offset`) from one to the next.
    pub dx: f64,
    pub dy: f64,
    pub use_offset: bool,
    /// Columns go to the left, rows downwards, when asked.
    pub copy_left: bool,
    pub copy_down: bool,
    /// Each row or column shifted by this much.
    pub shift: [f64; 2],
    /// The shapes copied and their copies made one group.
    pub group: bool,
    /// Added to each number variable at each copy, by name.
    pub steps: Vec<(String, f64)>,
    /// Lines of data, one per copy.
    pub data: String,
    /// The first line of the data holds the column names.
    pub titles: bool,
    /// All the codes as large as the one of the longest text.
    pub same_size: bool,
    /// The shapes copied are filled in too, as the first of the copies.
    pub fill_original: bool,
    pub problem: Option<String>,
    /// How tall what is under the fields was when last shown.
    pub below: f32,
    /// Where the window was when last shown.
    pub place: Option<egui::Rect>,
}

impl VarCopyForm {
    /// How many copies it makes: the grid of columns and lines holds the shapes copied in its
    /// first place, so the copies fill the rest; with data, one copy per line of it, the shapes
    /// copied taking the first when they are filled in too.
    pub(super) fn count(&self) -> usize {
        let (_, lines) = read_data(&self.data, self.titles);
        if lines.is_empty() {
            (self.cols.max(1) * self.rows.max(1)).saturating_sub(1)
        } else {
            lines.len() - usize::from(self.fill_original)
        }
    }

    /// What copy `k` is filled from, the shapes copied being 0 and the first copy 1.
    pub(super) fn source(&self, k: usize) -> Source {
        Source { steps: k, line: if self.fill_original { Some(k) } else { k.checked_sub(1) } }
    }

    /// Says which copy, or which line of the data, something wrong is in.
    pub(super) fn naming(&self, source: Source, data: &CopyData, why: &str) -> String {
        match source.line.filter(|_| !data.lines.is_empty()) {
            Some(line) => tf!("Line {} of the data: {}", line + 1 + usize::from(self.titles), why),
            None => tf!("Copy {}: {}", source.steps, why),
        }
    }
}

/// What a copy is filled from.
#[derive(Clone, Copy)]
pub(super) struct Source {
    /// How many steps its variables have moved on by.
    pub(super) steps: usize,
    /// Its line of the data, counted from 0.
    pub(super) line: Option<usize>,
}
