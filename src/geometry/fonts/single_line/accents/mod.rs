//! The letters a single-line font lacks, built from those it has: é from e and an accent drawn as
//! strokes, œ from o and e, « from two <.

use super::curves::smoothed;
use super::stroke_font::{StrokeFont, StrokeLetter};
use crate::geometry::geom::P;
use marks::{marked, Mark};
use signs::{dash, degree, euro, guillemet, joined, middle_dot, raised, times, written};

mod marks;
mod signs;

/// Each mark with the letters it goes on: a letter, then the same with the mark.
const MARKED: [(Mark, &str); 8] = [
    (Mark::Acute, "aáeéiíoóuúyýcćnńsśzźAÁEÉIÍOÓUÚYÝCĆNŃSŚZŹ"),
    (Mark::Grave, "aàeèiìoòuùAÀEÈIÌOÒUÙ"),
    (Mark::Circumflex, "aâeêiîoôuûAÂEÊIÎOÔUÛ"),
    (Mark::Caron, "cčeěnňrřsšzžCČEĚNŇRŘSŠZŽ"),
    (Mark::Diaeresis, "aäeëiïoöuüyÿAÄEËIÏOÖUÜYŸ"),
    (Mark::Tilde, "aãnñoõAÃNÑOÕ"),
    (Mark::Ring, "aåuůAÅUŮ"),
    (Mark::Cedilla, "cçsşCÇSŞ"),
];

/// Letters made of two run together.
const JOINED: [(char, char, char); 4] = [('œ', 'o', 'e'), ('Œ', 'O', 'E'), ('æ', 'a', 'e'), ('Æ', 'A', 'E')];

/// Signs written as others are, one after the other.
const SAME_AS: [(char, &str); 21] = [
    ('\u{a0}', " "),
    ('\u{202f}', " "),
    ('\u{2009}', " "),
    ('’', "'"),
    ('‘', "'"),
    ('ʼ', "'"),
    ('′', "'"),
    ('“', "\""),
    ('”', "\""),
    ('″', "\""),
    ('‚', ","),
    ('„', ",,"),
    ('…', "..."),
    ('‑', "-"),
    ('−', "-"),
    ('¨', "\""),
    ('´', "'"),
    ('¦', "|"),
    ('‹', "<"),
    ('›', ">"),
    ('⁄', "/"),
];

/// Small raised signs: each with the sign it is a small picture of.
const RAISED: [(char, char); 5] = [('¹', '1'), ('²', '2'), ('³', '3'), ('ª', 'a'), ('º', 'o')];

/// The points of a circle drawn before it is smoothed.
const CIRCLE_POINTS: usize = 16;

/// Builds every letter of the lists above that `font` lacks and has the parts of.
pub(super) fn complete(font: &mut StrokeFont) {
    for (ch, as_written) in SAME_AS {
        build(font, ch, |font| written(font, as_written));
    }
    for (ch, from) in RAISED {
        build(font, ch, |font| raised(font, from));
    }
    for (ch, first, second) in JOINED {
        build(font, ch, |font| joined(font, first, second));
    }
    for (mark, letters) in MARKED {
        let letters: Vec<char> = letters.chars().collect();
        for pair in letters.chunks_exact(2) {
            build(font, pair[1], |font| marked(font, pair[0], mark));
        }
    }
    build(font, '«', |font| guillemet(font, '<'));
    build(font, '»', |font| guillemet(font, '>'));
    build(font, '–', |font| dash(font, 1.2));
    build(font, '—', |font| dash(font, 1.8));
    build(font, '°', degree);
    build(font, '€', euro);
    build(font, '×', times);
    build(font, '·', middle_dot);
    build(font, '•', middle_dot);
}

/// Adds the letter `ch` made by `make`, when the font lacks it and has what it is made of.
fn build(font: &mut StrokeFont, ch: char, make: impl Fn(&StrokeFont) -> Option<StrokeLetter>) {
    if font.own(ch).is_none() {
        if let Some(letter) = make(font) {
            font.add(ch, letter);
        }
    }
}

/// How tall the small letters are, from the x.
fn small_height(font: &StrokeFont) -> f64 {
    font.own('x').and_then(|x| box_of(x.strokes())).map_or(font.capital() * 0.65, |(_, hi)| hi[1] - font.base())
}

fn circle(c: P, r: f64) -> Vec<P> {
    let points = (0..=CIRCLE_POINTS).map(|i| {
        let (sin, cos) = (std::f64::consts::TAU * (i % CIRCLE_POINTS) as f64 / CIRCLE_POINTS as f64).sin_cos();
        [c[0] + r * cos, c[1] + r * sin]
    });
    smoothed(&points.collect::<Vec<P>>(), r * 0.005)
}

/// The lowest and highest corner of a box round the strokes.
fn box_of(strokes: &[Vec<P>]) -> Option<(P, P)> {
    let mut points = strokes.iter().flatten();
    let first = *points.next()?;
    Some(points.fold((first, first), |(lo, hi), p| ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])])))
}
