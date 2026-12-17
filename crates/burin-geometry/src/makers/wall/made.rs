//! What the tests of the models on the wall share: building a model with some settings changed.

use crate::makers::{Common, Maker, MakerProblem, Piece, Values};

/// The pieces of `maker` at its start but for `changes`, on an 18 mm board with a 6 mm cutter.
pub(super) fn built(maker: &Maker, changes: &[(&str, f64)]) -> Result<Vec<Piece>, MakerProblem> {
    let mut values = Values::starting(maker.settings);
    for (key, v) in changes {
        let setting = maker.settings.iter().find(|s| s.key() == *key).unwrap();
        values.set(setting, *v);
    }
    maker.pieces(&values, &Common::new(18.0, 6.0, 0.2))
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
