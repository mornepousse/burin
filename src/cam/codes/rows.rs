//! Squares and bars as shapes.

use super::cells::Cells;
use super::drawing::RowHeight;
use super::outline::outlines;
use super::{CodeLook, CodeShapes};

/// The outlines of the dark squares, `margins` light squares added on the left, right, below and
/// above.
pub(super) fn shapes(cells: &Cells, heights: &[RowHeight], module: f64, margins: [usize; 4], look: &CodeLook) -> CodeShapes {
    let tall = |row: usize| match row.checked_sub(margins[3]).and_then(|r| heights.get(r)) {
        Some(RowHeight::Modules(modules)) => modules * module,
        Some(RowHeight::Share(share)) => share * look.bar_height,
        None => module,
    };
    let padded = cells.padded(margins);
    let cells = if look.inverted { padded.inverted() } else { padded };
    let xs: Vec<f64> = (0..=cells.columns()).map(|k| k as f64 * module).collect();
    let mut ys = vec![0.0];
    // From the bottom up.
    ys.extend((0..cells.rows()).rev().scan(0.0, |y, row| {
        *y += tall(row);
        Some(*y)
    }));
    let lowest = (0..heights.len()).map(|r| tall(r + margins[3])).fold(module, f64::min);
    CodeShapes {
        paths: outlines(&cells, &xs, &ys, lowest),
        width: xs[cells.columns()],
        height: ys[cells.rows()],
        module,
        narrowest: lowest,
    }
}
