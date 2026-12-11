//! Marks put over and under letters.

use super::{box_of, circle, small_height};
use crate::geometry::fonts::single_line::curves::smoothed;
use crate::geometry::fonts::single_line::stroke_font::{StrokeFont, StrokeLetter};
use crate::geometry::geom::P;

/// How far a mark is from its letter, as a share of a capital's height; the other sizes are too.
const MARK_GAP: f64 = 0.12;
/// How far each dot of a diaeresis is from its middle.
const DOT_SPREAD: f64 = 0.14;
/// The radius of the ring on å.
const RING_RADIUS: f64 = 0.09;
/// How far a step may stray from a round mark.
const MARK_SAG: f64 = 0.0005;

/// A mark put on a letter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Mark {
    Acute,
    Grave,
    Circumflex,
    Caron,
    Diaeresis,
    Tilde,
    Ring,
    Cedilla,
}

/// A letter with a mark over it, or under it.
pub(super) fn marked(font: &StrokeFont, ch: char, mark: Mark) -> Option<StrokeLetter> {
    let letter = font.own(ch)?;
    let mut strokes = if matches!(ch, 'i' | 'j') && mark != Mark::Cedilla { without_dot(font, letter) } else { letter.strokes().to_vec() };
    let (lo, hi) = box_of(&strokes)?;
    let k = font.capital();
    let at = if mark == Mark::Cedilla {
        [middle_of_level(&strokes, lo[1], lo[1] + 0.06 * k)?, lo[1]]
    } else {
        [middle_of_level(&strokes, hi[1] - 0.2 * (hi[1] - font.base()), hi[1])?, hi[1] + MARK_GAP * k]
    };
    let place = |p: P| [at[0] + p[0] * k, at[1] + p[1] * k];
    if mark == Mark::Diaeresis {
        strokes.extend(dots(font, at));
    } else {
        let drawn = drawing(mark);
        let drawn = if mark == Mark::Tilde || mark == Mark::Cedilla { smoothed(&drawn, MARK_SAG) } else { drawn };
        strokes.push(drawn.into_iter().map(place).collect());
    }
    Some(StrokeLetter::new(letter.left(), letter.right(), strokes))
}

/// A mark's line, in capital heights from the middle of its foot (a cedilla's, from its top).
fn drawing(mark: Mark) -> Vec<P> {
    match mark {
        Mark::Acute => vec![[-0.05, 0.0], [0.1, 0.17]],
        Mark::Grave => vec![[0.05, 0.0], [-0.1, 0.17]],
        Mark::Circumflex => vec![[-0.14, 0.0], [0.0, 0.16], [0.14, 0.0]],
        Mark::Caron => vec![[-0.14, 0.16], [0.0, 0.0], [0.14, 0.16]],
        Mark::Tilde => vec![[-0.17, 0.02], [-0.13, 0.07], [-0.07, 0.09], [0.0, 0.065], [0.07, 0.04], [0.13, 0.06], [0.17, 0.11]],
        Mark::Cedilla => vec![[0.01, 0.0], [-0.03, -0.09], [0.04, -0.1], [0.085, -0.14], [0.075, -0.195], [0.02, -0.23], [-0.07, -0.22]],
        Mark::Ring => circle([0.0, RING_RADIUS], RING_RADIUS),
        Mark::Diaeresis => Vec::new(),
    }
}

/// The two dots of a diaeresis: the font's own full stop, twice, or short lines without one.
fn dots(font: &StrokeFont, at: P) -> Vec<Vec<P>> {
    let k = font.capital();
    let stop = font.own('.').map(|l| l.strokes().to_vec()).filter(|s| !s.is_empty());
    let stop = stop.unwrap_or_else(|| vec![vec![[0.0, 0.0], [0.0, 0.05 * k]]]);
    let Some((lo, hi)) = box_of(&stop) else { return Vec::new() };
    let middle = (lo[0] + hi[0]) / 2.0;
    let one = |side: f64| stop.iter().map(move |s| s.iter().map(|p| [p[0] - middle + at[0] + side, p[1] - lo[1] + at[1]]).collect());
    one(-DOT_SPREAD * k).chain(one(DOT_SPREAD * k)).collect()
}

/// An i's or j's strokes without its dot: what is all above the small letters' height.
fn without_dot(font: &StrokeFont, letter: &StrokeLetter) -> Vec<Vec<P>> {
    let over = font.base() + small_height(font) * 0.85;
    let lowest = |s: &Vec<P>| s.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
    let left: Vec<Vec<P>> = letter.strokes().iter().filter(|s| lowest(s) < over).cloned().collect();
    if left.is_empty() {
        letter.strokes().to_vec()
    } else {
        left
    }
}

/// The middle, across, of what the strokes have between two heights.
fn middle_of_level(strokes: &[Vec<P>], low: f64, high: f64) -> Option<f64> {
    let mut across = (f64::MAX, f64::MIN);
    for step in strokes.iter().flat_map(|s| s.windows(2)) {
        // Eight places along each line, so that a long one counts where it crosses the level.
        for i in 0..=8 {
            let t = f64::from(i) / 8.0;
            let [x, y] = [0, 1].map(|k| step[0][k] + (step[1][k] - step[0][k]) * t);
            if (low..=high).contains(&y) {
                across = (across.0.min(x), across.1.max(x));
            }
        }
    }
    (across.0 <= across.1).then_some((across.0 + across.1) / 2.0)
}
