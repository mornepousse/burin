//! Codes made of separate dots.

use super::cells::Cells;
use super::CodeShapes;
use crate::geometry::geom::{circle, Path};

/// How wide a dot is, when the squares they are in the middle of are 1 wide.
const DOT: f64 = 0.8;

/// The narrowest place, in squares: a dot, or the material between two of them, which are never
/// closer than corner to corner, when it is the rest that is cut.
pub(super) fn narrowest(inverted: bool) -> f64 {
    if inverted {
        2f64.sqrt() - DOT
    } else {
        DOT
    }
}

/// The dots, each a circle, with `margins` squares around them; inverted, what is around them.
pub(super) fn shapes(cells: &Cells, module: f64, margins: [usize; 4], inverted: bool) -> CodeShapes {
    let padded = cells.padded(margins);
    let (columns, rows) = (padded.columns(), padded.rows());
    let dark = (0..rows).flat_map(|r| (0..columns).map(move |c| (c, r))).filter(|(c, r)| padded.is_dark(*c, *r));
    let paths = dark
        .map(|(c, r)| {
            let middle = [(c as f64 + 0.5) * module, ((rows - 1 - r) as f64 + 0.5) * module];
            Path::closed(circle(middle, DOT / 2.0 * module))
        })
        .collect();
    let (width, height) = (columns as f64 * module, rows as f64 * module);
    let shapes = CodeShapes { paths, width, height, module, narrowest: module };
    if inverted {
        shapes.inverted()
    } else {
        shapes
    }
}
