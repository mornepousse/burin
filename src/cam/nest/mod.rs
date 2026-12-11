//! Nesting: laying parts out on a sheet, or in an outline, with the least waste. The places are
//! worked out here, on plain boxes and outlines; the program moves the shapes to them.

use crate::geometry::geom::P;

mod board;
mod cells;
mod corner;
mod inside;
mod placer;
mod rows;
mod settings;
mod shape_grid;
#[cfg(test)]
mod tests;
mod true_shape;
mod types;

pub use inside::{holes_among, in_holes, in_outline};
pub use placer::Laid;
pub use rows::{in_rows, row_turn};
pub use settings::Settings;
pub use true_shape::by_shape;
pub use types::{BoxPart, ByShape, Guest, Hosting, InRows, RowCopy, Shape, ShapeLaid, ShapePlace, Sheet};

/// The most copies nesting fills the room left with.
const MOST_FILL: usize = 1000;

/// The nester's resolution at first, in millimetres.
pub const RESOLUTION_MM: f64 = 0.5;
/// How many inches a millimetre is, to show that resolution in inches.
pub const INCH_PER_MM: f64 = 0.03937007874;

/// The step a part gets when it may not turn: a full turn.
const NO_TURN: f64 = 360.0;

/// A point of a part turned about `centre` by the angle whose sine and cosine are `(s, k)`, after
/// being mirrored across `centre` if `flip`.
pub fn turned(p: P, centre: P, flip: bool, (s, k): (f64, f64)) -> P {
    let x = if flip { centre[0] - (p[0] - centre[0]) } else { p[0] };
    let (dx, dy) = (x - centre[0], p[1] - centre[1]);
    [centre[0] + dx * k - dy * s, centre[1] + dx * s + dy * k]
}

/// Puts the tallest parts first (the widest when the rows run up the sheet): `bounds` gives the
/// box around a part.
pub fn sort_tallest_first<T>(sized: &mut [T], along_x: bool, bounds: impl Fn(&T) -> (P, P)) {
    sized.sort_by(|a, b| {
        let height = |x: &T| {
            let (lo, hi) = bounds(x);
            if along_x {
                hi[1] - lo[1]
            } else {
                hi[0] - lo[0]
            }
        };
        height(b).total_cmp(&height(a))
    });
}
