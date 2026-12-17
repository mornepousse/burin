//! What the tests of the models on the wall share: building a model with some settings changed.

use crate::makers::{Common, Maker, MakerProblem, Piece, Values};

/// The pieces of `maker` at its start but for `changes`, on an 18 mm board with a 6 mm cutter.
pub(super) fn built(maker: &Maker, changes: &[(&str, f64)]) -> Result<Vec<Piece>, MakerProblem> {
    built_with_cutter(maker, changes, 6.0)
}

/// The same with a cutter of this diameter.
pub(super) fn built_with_cutter(maker: &Maker, changes: &[(&str, f64)], cutter: f64) -> Result<Vec<Piece>, MakerProblem> {
    let mut values = Values::starting(maker.settings);
    for (key, v) in changes {
        let setting = maker.settings.iter().find(|s| s.key() == *key).unwrap();
        values.set(setting, *v);
    }
    maker.pieces(&values, &Common::new(18.0, cutter, 0.2))
}

/// The middle of the box round a cut-out.
pub(super) fn middle_of(cut: &[[f64; 2]]) -> [f64; 2] {
    let (mut low, mut high) = ([f64::MAX; 2], [f64::MIN; 2]);
    for p in cut {
        for axis in 0..2 {
            low[axis] = low[axis].min(p[axis]);
            high[axis] = high[axis].max(p[axis]);
        }
    }
    [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0]
}

/// The piece called `name`.
pub(super) fn named<'a>(pieces: &'a [Piece], name: &str) -> &'a Piece {
    pieces.iter().find(|p| p.name() == name).unwrap()
}

/// The width and height of the box round a cut-out.
pub(super) fn size_of(cut: &[[f64; 2]]) -> [f64; 2] {
    let (mut low, mut high) = ([f64::MAX; 2], [f64::MIN; 2]);
    for p in cut {
        for axis in 0..2 {
            low[axis] = low[axis].min(p[axis]);
            high[axis] = high[axis].max(p[axis]);
        }
    }
    [high[0] - low[0], high[1] - low[1]]
}

/// Whether a square-cornered tool of this size, in the middle of a rectangular hole of that size cut by a cutter of
/// `radius`, goes all the way in: each corner of the hole is a round fillet of the cutter's radius.
pub(super) fn tool_seats(hole: [f64; 2], tool: [f64; 2], radius: f64) -> bool {
    let (hole_half, tool_half) = ([hole[0] / 2.0, hole[1] / 2.0], [tool[0] / 2.0, tool[1] / 2.0]);
    let centre_at = [hole_half[0] - radius, hole_half[1] - radius];
    let in_the_corner = tool_half[0] > centre_at[0] && tool_half[1] > centre_at[1];
    let inside_box = tool_half[0] <= hole_half[0] + 1e-9 && tool_half[1] <= hole_half[1] + 1e-9;
    let from_centre = (tool_half[0] - centre_at[0]).hypot(tool_half[1] - centre_at[1]);
    inside_box && (!in_the_corner || from_centre <= radius + 1e-9)
}
