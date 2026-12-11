//! The single-line fonts for engraving: letters drawn as strokes for the tool to follow.
//!
//! The fonts and where they come from are in `catalogue`; a font read and ready to write with is a
//! `StrokeFont`. Letters a font lacks (é, œ, «...) are built from those it has, in `accents`.

use super::{line_start, Caret, TextStyle, SLANT};
use crate::geometry::geom::{Path, P};
pub use catalogue::{SingleLineFont, SingleLineKind, SINGLE_LINE};
use stroke_font::StrokeFont;

mod accents;
mod catalogue;
mod curves;
mod read;
mod stroke_font;
#[cfg(test)]
mod tests;

/// Whether this font draws each letter as lines for the tool to follow, not outlines.
pub fn is_single_line(font: &str) -> bool {
    single_line_font(font).is_some()
}

/// The single-line font a text's style names.
pub fn single_line_font(name: &str) -> Option<&'static SingleLineFont> {
    SINGLE_LINE.iter().find(|f| f.name == name)
}

/// The letters of `text` as strokes in a single-line font, and where each one goes.
pub(super) fn single_line(
    text: &str,
    height: f64,
    origin: P,
    font: &SingleLineFont,
    style: &TextStyle,
    carets: &mut Vec<Caret>,
) -> Vec<Path> {
    let (letters, leans) = font.strokes(style.bold, style.italic);
    let k = height / letters.capital();
    let slant = if leans { SLANT } else { 0.0 };
    let mut paths = Vec::new();
    let mut first = 0;
    for (row, line) in text.split('\n').enumerate() {
        let gaps: f64 = (1..line.chars().count()).map(|i| style.letter_gap(first + i) * height).sum();
        let mut x = line_start(style.align, line_width(line, letters, k, style.spacing) + gaps);
        let y = -style.line_drop(row, height);
        for (i, ch) in letters.as_written(line).into_iter().enumerate() {
            if i > 0 {
                x += style.letter_gap(first + i) * height;
            }
            let Some(letter) = letters.letter(ch) else { continue };
            let advance = letter.width() * k * style.spacing;
            carets.push(Caret { index: first + i, row, x: origin[0] + x, advance, kern: 0.0, base: origin[1] + y });
            for stroke in letter.strokes() {
                let place = |p: &P| {
                    let (gx, gy) = ((p[0] - letter.left()) * k, (p[1] - letters.base()) * k);
                    [origin[0] + x + gx + gy * slant, origin[1] + y + gy]
                };
                paths.push(Path::open(stroke.iter().map(place).collect()));
            }
            x += advance;
        }
        first += line.chars().count() + 1;
    }
    paths
}

/// How wide a line's letters are together, `k` being the size of one of the font's units.
fn line_width(line: &str, letters: &StrokeFont, k: f64, spacing: f64) -> f64 {
    letters.as_written(line).into_iter().filter_map(|ch| letters.letter(ch)).map(|l| l.width() * k * spacing).sum()
}
