//! Writing for engraving: a short text in the single-line font, centred at a point.

use crate::fonts::{text_paths, TextAlign, TextStyle, SINGLE_LINE};
use crate::geom::P;
use crate::makers::Piece;

/// The place in the list of single-line fonts of the one the writing is in: the first.
const FONT: usize = 0;

/// The piece with `text` engraved, `height` tall (the capitals), its middle at `at`.
pub(super) fn engraved_at(piece: Piece, text: &str, height: f64, at: P) -> Piece {
    let style = TextStyle { font: SINGLE_LINE[FONT].name.into(), align: TextAlign::Centre, ..Default::default() };
    let origin = [at[0], at[1] - height / 2.0];
    text_paths(text, height, origin, &style).into_iter().fold(piece, |piece, path| piece.with_engraving(path.pts))
}

/// How wide `text` is when engraved `height` tall: from the left of its first stroke to the right of its last.
pub(super) fn width_of(text: &str, height: f64) -> f64 {
    let style = TextStyle { font: SINGLE_LINE[FONT].name.into(), align: TextAlign::Centre, ..Default::default() };
    let paths = text_paths(text, height, [0.0, 0.0], &style);
    let mut left = f64::MAX;
    let mut right = f64::MIN;
    for path in &paths {
        for point in &path.pts {
            left = left.min(point[0]);
            right = right.max(point[0]);
        }
    }
    if right < left {
        return 0.0;
    }
    right - left
}

/// The hours of a clock face in roman numerals, from one to twelve.
pub(super) const ROMAN: [&str; 12] = ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI", "XII"];
