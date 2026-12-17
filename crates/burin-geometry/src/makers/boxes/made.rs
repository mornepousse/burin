//! What the tests of the boxes share: building a model with some settings changed.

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

/// How far apart two closed lines are, at their nearest corners and sides, in mm.
fn distance_between(a: &[P], b: &[P]) -> f64 {
    let mut nearest = f64::MAX;
    for (first, second) in [(a, b), (b, a)] {
        for p in first {
            for k in 0..second.len() {
                let (s, e) = (second[k], second[(k + 1) % second.len()]);
                nearest = nearest.min(crate::geom::dist2_seg(*p, s, e).sqrt());
            }
        }
    }
    nearest
}

/// Checks that no two of these closed lines come nearer to each other than `least` mm.
pub(super) fn keep_apart(lines: &[Vec<P>], least: f64) {
    for i in 0..lines.len() {
        for j in i + 1..lines.len() {
            let apart = distance_between(&lines[i], &lines[j]);
            assert!(apart >= least - 1e-6, "lines {i} and {j} are {apart} mm apart");
        }
    }
}

/// The height of the top of a closed outline along the vertical line at `x`: the highest place its sides cross it.
pub(super) fn top_at(outline: &[P], x: f64) -> f64 {
    let mut top = f64::MIN;
    for k in 0..outline.len() {
        let (a, b) = (outline[k], outline[(k + 1) % outline.len()]);
        let (low, high) = (a[0].min(b[0]), a[0].max(b[0]));
        if x < low - 1e-9 || x > high + 1e-9 {
            continue;
        }
        let share = if high - low < 1e-12 { 0.0 } else { (x - a[0]) / (b[0] - a[0]) };
        top = top.max(if high - low < 1e-12 { a[1].max(b[1]) } else { a[1] + share * (b[1] - a[1]) });
    }
    top
}
