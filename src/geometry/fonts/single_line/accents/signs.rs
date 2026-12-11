//! Letters and signs made of others: œ, «, €, °.

use super::{box_of, circle, small_height};
use crate::geometry::fonts::single_line::stroke_font::{StrokeFont, StrokeLetter};

/// How small a raised sign is, and a guillemet's `<`.
const SMALL: f64 = 0.55;
/// The room at each side of a guillemet, as a share of a capital's height.
const SIDE_ROOM: f64 = 0.12;
/// The radius of the degree sign.
const DEGREE_RADIUS: f64 = 0.14;

/// The letters of `text` one after the other, as one.
pub(super) fn written(font: &StrokeFont, text: &str) -> Option<StrokeLetter> {
    let mut strokes = Vec::new();
    let mut x = 0.0;
    for ch in text.chars() {
        let letter = font.own(ch)?;
        strokes.extend(letter.moved(|p| [p[0] - letter.left() + x, p[1]]).strokes().iter().cloned());
        x += letter.width();
    }
    Some(StrokeLetter::new(0.0, x, strokes))
}

/// A letter made small, up against the top of the capitals.
pub(super) fn raised(font: &StrokeFont, ch: char) -> Option<StrokeLetter> {
    let letter = font.own(ch)?;
    let top = box_of(letter.strokes())?.1[1];
    let up = font.base() + font.capital() - top * SMALL;
    Some(letter.moved(|p| [p[0] * SMALL, p[1] * SMALL + up]))
}

/// Two letters run together: the second starts where the first's lines end.
pub(super) fn joined(font: &StrokeFont, first: char, second: char) -> Option<StrokeLetter> {
    let (a, b) = (font.own(first)?, font.own(second)?);
    let touching = box_of(a.strokes())?.1[0] - box_of(b.strokes())?.0[0];
    // Letters that join up already, as in a script, overlap further than that: left as they are.
    let across = touching.min(a.right() - b.left());
    let b = b.moved(|p| [p[0] + across, p[1]]);
    let strokes = [a.strokes(), b.strokes()].concat();
    Some(StrokeLetter::new(a.left(), b.right(), strokes))
}

/// Two small `<` or `>`, half way up the small letters.
pub(super) fn guillemet(font: &StrokeFont, ch: char) -> Option<StrokeLetter> {
    let letter = font.own(ch)?;
    let (lo, hi) = box_of(letter.strokes())?;
    let middle = font.base() + small_height(font) / 2.0;
    let one = |x: f64| letter.moved(|p| [(p[0] - lo[0]) * SMALL + x, (p[1] - (lo[1] + hi[1]) / 2.0) * SMALL + middle]);
    let (wide, side) = ((hi[0] - lo[0]) * SMALL, font.capital() * SIDE_ROOM);
    let strokes = [one(side), one(side + wide * 0.8)].iter().flat_map(|l| l.strokes().to_vec()).collect();
    Some(StrokeLetter::new(0.0, 2.0 * side + 1.8 * wide, strokes))
}

/// The hyphen made `longer` times as long.
pub(super) fn dash(font: &StrokeFont, longer: f64) -> Option<StrokeLetter> {
    Some(font.own('-')?.moved(|p| [p[0] * longer, p[1]]))
}

pub(super) fn degree(font: &StrokeFont) -> Option<StrokeLetter> {
    let k = font.capital();
    let (r, side) = (DEGREE_RADIUS * k, DEGREE_RADIUS * k * 0.8);
    Some(StrokeLetter::new(0.0, 2.0 * (r + side), vec![circle([side + r, font.base() + k - r], r)]))
}

/// The euro: a C with two bars across its left side.
pub(super) fn euro(font: &StrokeFont) -> Option<StrokeLetter> {
    let letter = font.own('C')?;
    let (lo, hi) = box_of(letter.strokes())?;
    let wide = hi[0] - lo[0];
    let mut strokes = letter.strokes().to_vec();
    for share in [0.4, 0.6] {
        let y = font.base() + font.capital() * share;
        strokes.push(vec![[lo[0] - wide * 0.15, y], [lo[0] + wide * 0.65, y]]);
    }
    Some(StrokeLetter::new(letter.left() - wide * 0.15, letter.right(), strokes))
}

/// The multiplication sign: the plus turned by an eighth of a turn.
pub(super) fn times(font: &StrokeFont) -> Option<StrokeLetter> {
    let plus = font.own('+')?;
    let (lo, hi) = box_of(plus.strokes())?;
    let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    let s = std::f64::consts::FRAC_1_SQRT_2;
    let turned = plus.moved(|p| [c[0] + (p[0] - c[0] - p[1] + c[1]) * s, c[1] + (p[0] - c[0] + p[1] - c[1]) * s]);
    Some(StrokeLetter::new(plus.left(), plus.right(), turned.strokes().to_vec()))
}

/// The full stop, raised half way up the small letters.
pub(super) fn middle_dot(font: &StrokeFont) -> Option<StrokeLetter> {
    let up = small_height(font) / 2.0;
    let stop = font.own('.')?;
    let raised = stop.moved(|p| [p[0], p[1] + up]);
    Some(StrokeLetter::new(stop.left(), stop.right(), raised.strokes().to_vec()))
}
