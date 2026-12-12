//! Reading the two kinds of files the single-line fonts are in.

use super::curves::{along_curve, smoothed};
use super::stroke_font::{StrokeFont, StrokeLetter};
use crate::geom::P;
use std::collections::HashMap;

/// The code of the first letter of a Hershey font's file, the space.
const FIRST_LETTER: u32 = 32;

/// How far a step of a curve may stray from it, as a share of a capital's height: 0.003 mm on
/// letters 10 mm high.
const SAG: f64 = 0.0003;

/// Reads a Hershey font: one letter a line from the space on, each a number, a count of points, then the
/// points as pairs of letters counted from `R`, with ` R` lifting the pen. The first pair is the letter's edges.
pub(super) fn jhf(text: &str) -> StrokeFont {
    let letters: HashMap<char, StrokeLetter> =
        (FIRST_LETTER..).zip(text.lines()).filter_map(|(code, line)| Some((char::from_u32(code)?, jhf_letter(line)))).collect();
    // The capital's height and the baseline, from the H.
    let ys = letters.get(&'H').into_iter().flat_map(|h| h.strokes().iter().flatten().map(|p| p[1]));
    let (base, top) = ys.fold((f64::MAX, f64::MIN), |(lo, hi), y| (lo.min(y), hi.max(y)));
    StrokeFont::new(letters, base, top)
}

fn jhf_letter(line: &str) -> StrokeLetter {
    let bytes = line.as_bytes();
    if bytes.len() < 10 {
        return StrokeLetter::default();
    }
    let pair = |i: usize| (f64::from(bytes[i]) - f64::from(b'R'), f64::from(bytes[i + 1]) - f64::from(b'R'));
    let (left, right) = pair(8);
    let mut strokes = vec![Vec::new()];
    for i in (10..bytes.len() - 1).step_by(2) {
        if bytes[i] == b' ' && bytes[i + 1] == b'R' {
            strokes.push(Vec::new());
        } else {
            let (x, y) = pair(i);
            // `strokes` starts with one stroke and only grows.
            if let Some(stroke) = strokes.last_mut() {
                stroke.push([x, -y]);
            }
        }
    }
    strokes.retain(|s| s.len() >= 2);
    StrokeLetter::new(left, right, strokes)
}

/// Reads a font packed by assets/fonts/single-line/convert.py, which says how it is written.
pub(super) fn packed(bytes: &[u8]) -> StrokeFont {
    let bytes = miniz_oxide::inflate::decompress_to_vec_zlib(bytes).unwrap_or_default();
    let text = String::from_utf8(bytes).unwrap_or_default();
    let mut lines = text.lines();
    let smooth = lines.next() == Some("smooth 1");
    let capital = lines.next().and_then(|l| l.strip_prefix("capital ")?.parse().ok()).unwrap_or(1.0);
    let letters = lines.filter_map(|line| packed_letter(line, smooth, capital * SAG)).collect();
    StrokeFont::new(letters, 0.0, capital)
}

/// One line of a packed font: a letter, its edges and its strokes, curves in steps that stray no more than `sag`.
fn packed_letter(line: &str, smooth: bool, sag: f64) -> Option<(char, StrokeLetter)> {
    let mut parts = line.split('|');
    let mut head = parts.next()?.split(' ');
    let ch = char::from_u32(u32::from_str_radix(head.next()?, 16).ok()?)?;
    let (left, right) = (head.next()?.parse().ok()?, head.next()?.parse().ok()?);
    let strokes = parts.map(|stroke| packed_stroke(stroke, sag));
    let strokes = strokes.map(|s| if smooth { smoothed(&s, sag) } else { s }).filter(|s| s.len() >= 2).collect();
    Some((ch, StrokeLetter::new(left, right, strokes)))
}

/// A stroke's points: the first, then steps from each to the next, or `c` and a curve's three points.
fn packed_stroke(stroke: &str, sag: f64) -> Vec<P> {
    let mut words = stroke.split(' ').peekable();
    let mut at = [0.0, 0.0];
    let mut pts = Vec::new();
    while let Some(word) = words.peek() {
        let curve = *word == "c";
        if curve {
            words.next();
        }
        let mut step = || -> Option<P> {
            let x: f64 = words.next()?.parse().ok()?;
            let y: f64 = words.next()?.parse().ok()?;
            Some([at[0] + x, at[1] + y])
        };
        let Some(first) = step() else { break };
        if curve {
            let (Some(second), Some(end)) = (step(), step()) else { break };
            along_curve([at, first, second, end], sag, &mut pts);
            at = end;
        } else {
            pts.push(first);
            at = first;
        }
    }
    pts
}
