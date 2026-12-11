//! The cells of the grid nesting by shape draws on: taking them, and finding them free.

use crate::geometry::geom::P;

/// The cells of a grid, a row of them being 64-bit words with a bit a cell, set where the cell is
/// not free.
pub(super) type Rows = Vec<Vec<u64>>;

/// A place on the grid of a sheet: the sheet, then the way the part lies, then its cell.
pub(super) type Place = (usize, (usize, usize, usize));

/// How far a point is from a segment.
pub(super) fn seg_dist(p: P, a: P, b: P) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l = dx * dx + dy * dy;
    let t = if l > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
}

/// Whether the cells `a` to `b` (past the last) of row `y` are all free.
pub(super) fn cells_free(rows: &[Vec<u64>], y: usize, a: usize, b: usize) -> bool {
    let mut i = a;
    while i < b {
        let (w, bit) = (i / 64, i % 64);
        let n = (64 - bit).min(b - i);
        let mask = if n == 64 { u64::MAX } else { ((1u64 << n) - 1) << bit };
        if rows[y][w] & mask != 0 {
            return false;
        }
        i += n;
    }
    true
}

/// Takes the cells `a` to `b` (past the last) of row `y`.
pub(super) fn fill_cells(rows: &mut [Vec<u64>], y: usize, a: usize, b: usize) {
    for i in a..b {
        rows[y][i / 64] |= 1 << (i % 64);
    }
}

/// The middle of cell (`ix`, `iy`) of a grid of cells `cell` wide that starts at `origin`.
pub(super) fn cell_centre(origin: P, cell: f64, ix: usize, iy: usize) -> P {
    [origin[0] + (ix as f64 + 0.5) * cell, origin[1] + (iy as f64 + 0.5) * cell]
}
