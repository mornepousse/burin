//! The corner nesting starts in: turning a box on the sheet into one on its board, and back.

use super::board::Board;
use crate::geometry::geom::P;

/// How a box on a sheet turns into one on its `Board`, and back.
#[derive(Clone, Copy)]
pub(super) struct Corner {
    w: f64,
    h: f64,
    border: f64,
    right: bool,
    top: bool,
    along_x: bool,
}

impl Corner {
    /// The corner of a sheet `w` by `h` with a `border` kept free: a right one, a top one, and
    /// whether the rows run along X.
    pub(super) fn new(w: f64, h: f64, border: f64, (right, top): (bool, bool), along_x: bool) -> Corner {
        Corner { w, h, border, right, top, along_x }
    }

    pub(super) fn on_board(&self, lo: P, hi: P) -> (P, P) {
        let x = if self.right { [self.w - hi[0], self.w - lo[0]] } else { [lo[0], hi[0]] };
        let y = if self.top { [self.h - hi[1], self.h - lo[1]] } else { [lo[1], hi[1]] };
        let (u, v) = if self.along_x { (x, y) } else { (y, x) };
        ([u[0] - self.border, v[0] - self.border], [u[1] - self.border, v[1] - self.border])
    }

    /// The bottom left corner, on the sheet, of a box `size` wide and high at `at` on the board.
    pub(super) fn on_sheet(&self, at: P, size: P) -> P {
        let (x, y) = if self.along_x { (at[0], at[1]) } else { (at[1], at[0]) };
        let (x, y) = (x + self.border, y + self.border);
        [if self.right { self.w - x - size[0] } else { x }, if self.top { self.h - y - size[1] } else { y }]
    }

    pub(super) fn board(&self, taken: Vec<(P, P)>) -> Board {
        let (w, h) = (self.w - 2.0 * self.border, self.h - 2.0 * self.border);
        let (run, depth) = if self.along_x { (w, h) } else { (h, w) };
        Board { run, depth, taken }
    }

    /// The first free place on the board for a box `size` wide and high, `clear` away from the
    /// others: taken, and given as its bottom left corner on the sheet.
    pub(super) fn take(&self, board: &mut Board, size: P, clear: f64) -> Option<P> {
        let (run, depth) = if self.along_x { (size[0], size[1]) } else { (size[1], size[0]) };
        let at = board.spot(run, depth, clear)?;
        board.taken.push((at, [at[0] + run, at[1] + depth]));
        Some(self.on_sheet(at, size))
    }
}
