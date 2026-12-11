//! How a text is written: its font, bold, italic, alignment and the spacing of its letters and lines.

use serde::{Deserialize, Serialize};

/// Lines of text are this many capital heights apart.
pub(super) const LINE_GAP: f64 = 1.5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextAlign {
    #[default]
    Left,
    Centre,
    Right,
}

/// How a text is written. An empty font name is Burin's own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextStyle {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub font: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bold: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub italic: bool,
    /// How thick the strokes are, as fonts say it, for a font that comes in several weights; none
    /// asked for at 0, when `bold` says it.
    #[serde(default, skip_serializing_if = "is_none_asked")]
    pub weight: u16,
    /// The pairs of letters the font brings closer are, whatever table it keeps them in. Texts drawn
    /// before this was looked at keep the old tables alone.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub kerning: bool,
    /// Letters that touch, or the parts of one that overlap, are one outline.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub joined: bool,
    #[serde(default)]
    pub align: TextAlign,
    /// How far apart the letters are, as a share of their own widths: 1 as the font has them, which is
    /// the spacing at first.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub spacing: f64,
    /// How far apart lines are, in capital heights.
    #[serde(default = "line_gap", skip_serializing_if = "is_line_gap")]
    pub line_spacing: f64,
    /// Upright writing: letters one under another, each standing up, the lines as columns from right
    /// to left. This is turned on for a font whose name starts with `@`
    /// and kept with the text's font (version 3).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub vertical: bool,
    /// Space added before each letter by clicking between letters, in capital heights, by the
    /// letter's place in the whole text (the per-letter offset).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub letter_gaps: Vec<f64>,
    /// Space added above each line by clicking between lines, in capital heights (the
    /// line offset).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub line_gaps: Vec<f64>,
}

impl TextStyle {
    pub(super) fn letter_gap(&self, index: usize) -> f64 {
        self.letter_gaps.get(index).copied().unwrap_or(0.0)
    }

    /// How far below the first baseline line `row`'s baseline is.
    pub(super) fn line_drop(&self, row: usize, height: f64) -> f64 {
        (1..=row).map(|r| self.line_spacing + self.line_gaps.get(r).copied().unwrap_or(0.0)).sum::<f64>() * height
    }
}

impl TextStyle {
    pub fn is_default(&self) -> bool {
        *self == TextStyle::default()
    }
}

impl Default for TextStyle {
    fn default() -> Self {
        TextStyle {
            font: String::new(),
            bold: false,
            italic: false,
            weight: 0,
            kerning: false,
            joined: false,
            align: TextAlign::Left,
            spacing: 1.0,
            line_spacing: LINE_GAP,
            vertical: false,
            letter_gaps: Vec::new(),
            line_gaps: Vec::new(),
        }
    }
}

fn one() -> f64 {
    1.0
}
fn is_one(v: &f64) -> bool {
    *v == 1.0
}
fn is_none_asked(weight: &u16) -> bool {
    *weight == 0
}
fn line_gap() -> f64 {
    LINE_GAP
}
fn is_line_gap(v: &f64) -> bool {
    *v == LINE_GAP
}
