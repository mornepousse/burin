//! What the tests of the games share: building a model with some settings changed.

use crate::geom::P;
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

/// The piece called `name`.
pub(super) fn named<'a>(pieces: &'a [Piece], name: &str) -> &'a Piece {
    pieces.iter().find(|p| p.name() == name).unwrap()
}

/// The lowest corner and the highest corner of the box round some points.
pub(super) fn bounds(points: &[P]) -> (P, P) {
    let mut low = [f64::MAX; 2];
    let mut high = [f64::MIN; 2];
    for p in points {
        for axis in 0..2 {
            low[axis] = low[axis].min(p[axis]);
            high[axis] = high[axis].max(p[axis]);
        }
    }
    (low, high)
}

/// The width and height of the box round some points.
pub(super) fn size_of(points: &[P]) -> [f64; 2] {
    let (low, high) = bounds(points);
    [high[0] - low[0], high[1] - low[1]]
}

/// The middle of the box round some points.
pub(super) fn middle_of(points: &[P]) -> P {
    let (low, high) = bounds(points);
    [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0]
}
