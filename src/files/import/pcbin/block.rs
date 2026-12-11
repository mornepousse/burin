//! The parts of a Gerber file drawn once and put down several times: step and repeat, and
//! apertures that are drawings of their own.

use super::loops::{combine, moved};
use crate::geometry::geom::P;
use i_overlay::core::overlay_rule::OverlayRule;

/// The most copies a step and repeat makes.
const MOST_COPIES: usize = 2_000;
/// The most points the copies have together.
const MOST_POINTS: usize = 5_000_000;

/// What a part drawn on its own becomes when it ends.
pub(super) enum Use {
    /// Copies in columns and rows, a step from one to the next.
    Copies { columns: usize, rows: usize, step: P },
    /// An aperture of this number.
    Aperture(u32),
}

/// A part being drawn on its own, and what was drawn before it.
pub(super) struct Block {
    pub(super) becomes: Use,
    pub(super) before: Vec<Vec<P>>,
    /// How many lines were drawn before it.
    pub(super) lines_before: usize,
    pub(super) dark_before: bool,
}

impl Use {
    /// A step and repeat's columns, rows and steps, as `X3Y2I5.0J4.0` gives them, a length of
    /// the file's being `unit` of the job's; none when there is but one copy.
    pub(super) fn copies(text: &str, unit: f64) -> Option<Use> {
        let number = |letter: char| {
            let rest = &text[text.find(letter)? + 1..];
            rest[..rest.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(rest.len())].trim().parse::<f64>().ok()
        };
        let count = |letter: char| number(letter).unwrap_or(1.0).clamp(1.0, MOST_COPIES as f64) as usize;
        let step = ['I', 'J'].map(|l| number(l).unwrap_or(0.0) * unit);
        let (columns, rows) = (count('X'), count('Y'));
        (columns * rows > 1).then_some(Use::Copies { columns, rows, step })
    }
}

/// Where each copy goes, the first where it is drawn.
pub(super) fn places(columns: usize, rows: usize, step: P) -> impl Iterator<Item = P> {
    (0..rows).flat_map(move |r| (0..columns).map(move |c| [c as f64 * step[0], r as f64 * step[1]])).take(MOST_COPIES)
}

/// An area and its copies, put together.
pub(super) fn copied(area: &[Vec<P>], columns: usize, rows: usize, step: P) -> Vec<Vec<P>> {
    let points = area.iter().map(Vec::len).sum::<usize>().max(1);
    let all: Vec<Vec<P>> =
        places(columns, rows, step).take(MOST_POINTS / points).flat_map(|at| area.iter().map(move |l| moved(l, at))).collect();
    combine(&[], &all, OverlayRule::Union)
}
