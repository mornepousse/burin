//! The gaps between letters and between lines: where each letter was put, and the clicks that move them closer or apart.

use super::{letter_carets, TextStyle};
use crate::geometry::geom::P;

/// How much one click moves letters or lines, as a share of the letter's advance or the line's
/// height.
pub(super) const KERN_STEP: f64 = 0.05;
/// The same with Ctrl held: a bigger step, as a share of the same.
pub(super) const KERN_STEP_COARSE: f64 = 0.2;
/// A letter's advance can't be brought under this share of itself.
pub(super) const LEAST_ADVANCE_SHARE: f64 = 0.1;
/// Where a letter that would come closer than that is put instead: back by this share of its advance.
const CLOSEST_OFFSET_SHARE: f64 = -0.1;

/// A place between two letters (the letter after it, by its place in the text) or between two
/// lines (the line below), where a click moves them closer or apart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TextGap {
    Letter(usize),
    Line(usize),
}

/// Where a letter was put: its place in the whole text, its line, where it starts across from the
/// line's start (with the origin added), its advance, the font's kerning before it, and its baseline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Caret {
    pub(super) index: usize,
    pub(super) row: usize,
    pub x: f64,
    pub(super) advance: f64,
    pub(super) kern: f64,
    pub base: f64,
}

/// The gap between letters or lines at `p`, within `reach` across.
pub fn gap_at(text: &str, height: f64, origin: P, style: &TextStyle, p: P, reach: f64) -> Option<TextGap> {
    let carets = letter_carets(text, height, origin, style);
    for (i, c) in carets.iter().enumerate() {
        let follows = i > 0 && carets[i - 1].row == c.row;
        if follows && (p[0] - c.x).abs() <= reach && p[1] >= c.base - height * 0.25 && p[1] <= c.base + height {
            return Some(TextGap::Letter(c.index));
        }
    }
    let rows = carets.last().map_or(0, |c| c.row);
    for row in 1..=rows {
        let (Some(above), Some(below)) = (carets.iter().find(|c| c.row == row - 1), carets.iter().find(|c| c.row == row)) else { continue };
        let (lo, hi) = (below.base + height, above.base - height * 0.25);
        let left = carets.iter().filter(|c| c.row + 1 >= row && c.row <= row).map(|c| c.x).fold(f64::MAX, f64::min);
        let right = carets.iter().filter(|c| c.row + 1 >= row && c.row <= row).map(|c| c.x + c.advance).fold(f64::MIN, f64::max);
        let (lo, hi) = if lo < hi { (lo, hi) } else { ((lo + hi) / 2.0 - reach, (lo + hi) / 2.0 + reach) };
        if p[1] >= lo && p[1] <= hi && p[0] >= left && p[0] <= right {
            return Some(TextGap::Line(row));
        }
    }
    None
}

/// One click on a gap: closer, or apart with Shift; Ctrl for a bigger step.
pub fn adjust_gap(text: &str, height: f64, origin: P, style: &mut TextStyle, gap: TextGap, apart: bool, coarse: bool) -> bool {
    let step = if coarse { KERN_STEP_COARSE } else { KERN_STEP };
    let sign = if apart { 1.0 } else { -1.0 };
    match gap {
        TextGap::Letter(index) => {
            let Some(c) = letter_carets(text, height, origin, style).into_iter().find(|c| c.index == index) else { return false };
            let mut total = c.kern + style.letter_gap(index) * height + sign * c.advance * step;
            if total + c.advance < c.advance * LEAST_ADVANCE_SHARE {
                total = c.advance * CLOSEST_OFFSET_SHARE;
            }
            if style.letter_gaps.len() <= index {
                style.letter_gaps.resize(index + 1, 0.0);
            }
            style.letter_gaps[index] = (total - c.kern) / height;
        }
        TextGap::Line(row) => {
            // Lines can't come closer than one line's height; the first doesn't move.
            if row == 0 {
                return false;
            }
            let now = (style.line_spacing + style.line_gaps.get(row).copied().unwrap_or(0.0)) * height;
            let wanted = (now + sign * height * step).max(height);
            if style.line_gaps.len() <= row {
                style.line_gaps.resize(row + 1, 0.0);
            }
            style.line_gaps[row] = wanted / height - style.line_spacing;
        }
    }
    while style.letter_gaps.last() == Some(&0.0) {
        style.letter_gaps.pop();
    }
    while style.line_gaps.last() == Some(&0.0) {
        style.line_gaps.pop();
    }
    true
}

/// The same for all the letters of the line that gap `index` is in: every gap between two of them
/// changes by the same, a step of their average width.
pub fn adjust_line(text: &str, height: f64, origin: P, style: &mut TextStyle, index: usize, apart: bool, coarse: bool) -> bool {
    let carets = letter_carets(text, height, origin, style);
    let Some(row) = carets.iter().find(|c| c.index == index).map(|c| c.row) else { return false };
    let line: Vec<&Caret> = carets.iter().filter(|c| c.row == row).collect();
    if line.len() < 2 {
        return false;
    }
    let average = line.iter().map(|c| c.advance).sum::<f64>() / line.len() as f64;
    let step = average * if coarse { KERN_STEP_COARSE } else { KERN_STEP } * if apart { 1.0 } else { -1.0 };
    for c in &line[1..] {
        if style.letter_gaps.len() <= c.index {
            style.letter_gaps.resize(c.index + 1, 0.0);
        }
        // A letter never goes back past the start of the one before it.
        let now = c.kern + style.letter_gaps[c.index] * height;
        let least = c.advance * (LEAST_ADVANCE_SHARE - 1.0);
        style.letter_gaps[c.index] = ((now + step).max(least.min(now)) - c.kern) / height;
    }
    true
}
