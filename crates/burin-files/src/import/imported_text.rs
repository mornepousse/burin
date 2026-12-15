//! A text read from a drawing file, to be written again as a text shape of the job.

use super::affine::{apply, Affine};
use burin_geometry::fonts::TextAlign;
use burin_geometry::geom::P;

/// The tallest text that is taken for one, in the job's units: past it the file is damaged.
const TALLEST: f64 = 1.0e6;

/// A text of a drawing, in the job's units.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportedText {
    /// Its words, a line break between its lines.
    pub words: String,
    /// Where its first line's baseline starts (or has its middle or its end, as `align` says).
    pub at: P,
    /// The height of its capitals.
    pub height: f64,
    /// Turned anticlockwise, in degrees.
    pub angle: f64,
    pub align: TextAlign,
    /// The layer it is on; empty when the file names none.
    pub layer: String,
}

impl ImportedText {
    /// A text at `at`, upright, on no layer.
    pub(crate) fn new(words: String, at: P, height: f64, align: TextAlign) -> ImportedText {
        ImportedText { words, at, height, angle: 0.0, align, layer: String::new() }
    }

    /// Whether it can be written: it has words, and its numbers make sense.
    pub fn is_sane(&self) -> bool {
        !self.words.trim().is_empty()
            && self.at.iter().all(|v| v.is_finite() && v.abs() < TALLEST * 1.0e3)
            && self.height > 0.0
            && self.height < TALLEST
            && self.angle.is_finite()
    }

    /// The same text where `m` takes it: its place moved, its line turned, its letters as much
    /// taller as `m` makes what stands across its line. A mirrored text stays readable.
    #[must_use]
    pub(crate) fn placed(self, m: &Affine) -> ImportedText {
        let (s, c) = self.angle.to_radians().sin_cos();
        let along = [m[0] * c + m[2] * s, m[1] * c + m[3] * s];
        let length = along[0].hypot(along[1]);
        let area = (m[0] * m[3] - m[1] * m[2]).abs();
        let height = if length > 0.0 { self.height * area / length } else { 0.0 };
        ImportedText { at: apply(m, self.at), height, angle: along[1].atan2(along[0]).to_degrees(), ..self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_moved_turned_and_grown_with_its_drawing() {
        let text = ImportedText::new("A".into(), [1.0, 0.0], 2.0, TextAlign::Left);
        // Turned a quarter anticlockwise and twice as big, then moved 10 right.
        let placed = text.placed(&[0.0, 2.0, -2.0, 0.0, 10.0, 0.0]);
        assert!((placed.at[0] - 10.0).abs() < 1e-9 && (placed.at[1] - 2.0).abs() < 1e-9, "{:?}", placed.at);
        assert!((placed.angle - 90.0).abs() < 1e-9 && (placed.height - 4.0).abs() < 1e-9, "{placed:?}");
        // Turned upside down by a page counted downwards it stays upright.
        let flipped = ImportedText::new("A".into(), [0.0, 0.0], 1.0, TextAlign::Left).placed(&[1.0, 0.0, 0.0, -1.0, 0.0, 5.0]);
        assert!(flipped.angle.abs() < 1e-9 && (flipped.height - 1.0).abs() < 1e-9 && flipped.is_sane());
        assert!(!ImportedText::new(" ".into(), [0.0, 0.0], 1.0, TextAlign::Left).is_sane());
        assert!(!ImportedText::new("A".into(), [f64::NAN, 0.0], 1.0, TextAlign::Left).is_sane());
    }
}
