//! Putting parts down in rows on a sheet, one after the other.

use super::board::Board;
use super::corner::Corner;
use super::{Settings, Sheet};
use crate::geometry::geom::{self, P};

/// Where parts go on a sheet when nesting in rows: around what's there already, each at the
/// first free place, or on a clear sheet in plain rows, ready to saw apart.
pub(super) struct Placer {
    pub(super) corner: Corner,
    /// What is taken on each sheet, the one being filled first.
    pub(super) boards: Vec<Board>,
    /// Around what's there already.
    around: bool,
    along_x: bool,
    /// The sheet's room along the rows, and across them.
    primary: f64,
    secondary: f64,
    pub(super) clear: f64,
    /// The plain rows: where the next part goes along the row, where the row starts, how deep it
    /// is, and the sheet it is on.
    u: f64,
    v: f64,
    row: f64,
    sheet: usize,
}

impl Placer {
    pub(super) fn new(sheet: &Sheet, set: &Settings) -> Placer {
        let corner = Corner::new(sheet.w, sheet.h, set.border, (set.from_right, set.from_top), set.along_x);
        let there: Vec<(P, P)> =
            sheet.there.iter().filter_map(|p| geom::bbox(std::slice::from_ref(p))).map(|(lo, hi)| corner.on_board(lo, hi)).collect();
        let (w, h) = (sheet.w - 2.0 * set.border, sheet.h - 2.0 * set.border);
        let (primary, secondary) = if set.along_x { (w, h) } else { (h, w) };
        Placer {
            boards: vec![corner.board(there.clone())],
            around: !there.is_empty(),
            corner,
            along_x: set.along_x,
            primary,
            secondary,
            clear: set.clear,
            u: 0.0,
            v: 0.0,
            row: 0.0,
            sheet: 0,
        }
    }

    /// Puts down a part `size` wide and high.
    pub(super) fn lay(&mut self, size: P) -> Laid {
        let (run, depth) = if self.along_x { (size[0], size[1]) } else { (size[1], size[0]) };
        let fits = run <= self.primary + geom::SAME && depth <= self.secondary + geom::SAME;
        let (to, on) = if self.around && fits {
            let mut k = 0;
            loop {
                if k == self.boards.len() {
                    self.boards.push(self.corner.board(Vec::new()));
                }
                if let Some(to) = self.corner.take(&mut self.boards[k], size, self.clear) {
                    break (to, k);
                }
                k += 1;
            }
        } else {
            if self.u > 0.0 && self.u + run > self.primary {
                self.u = 0.0;
                self.v += self.row + self.clear;
                self.row = 0.0;
            }
            // No room left on this sheet: start the next one.
            if self.v > 0.0 && self.v + depth > self.secondary {
                self.sheet += 1;
                self.u = 0.0;
                self.v = 0.0;
                self.row = 0.0;
            }
            let at = [self.u, self.v];
            self.u += run + self.clear;
            self.row = self.row.max(depth);
            while self.boards.len() <= self.sheet {
                self.boards.push(self.corner.board(Vec::new()));
            }
            self.boards[self.sheet].taken.push((at, [at[0] + run, at[1] + depth]));
            (self.corner.on_sheet(at, size), self.sheet)
        };
        Laid { to, on, fits, whole: run <= self.primary && depth <= self.secondary }
    }

    /// Whether the plain rows run past the sheet's far side.
    pub(super) fn over(&self) -> bool {
        self.v + self.row > self.secondary
    }
}

/// Where `Placer::lay` put a part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Laid {
    /// Its bottom left corner on the sheet, and the sheet: 0 for the one being filled, the others
    /// new ones after it.
    pub to: P,
    pub on: usize,
    /// It fits across the sheet, give or take a hair.
    pub(super) fits: bool,
    /// It fits across the sheet exactly, so it counts as placed.
    pub whole: bool,
}
