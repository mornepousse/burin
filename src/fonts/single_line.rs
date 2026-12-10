//! The single-line fonts for engraving: letters drawn as strokes for the tool to follow.

use super::{line_start, Caret, TextStyle, SLANT};
use crate::geom::{Path, P};

/// The single-line fonts: their names, and the drawings for upright and bold.
pub const SINGLE_LINE: [(&str, &str, &str); 2] = [
    ("Single Line Sans", include_str!("../../assets/fonts/futural.jhf"), include_str!("../../assets/fonts/futuram.jhf")),
    ("Single Line Script", include_str!("../../assets/fonts/scripts.jhf"), include_str!("../../assets/fonts/scripts.jhf")),
];

/// A single-line letter: its left and right edges, and its strokes, in the font's units with y going up.
#[derive(Clone, Debug, Default)]
pub struct Stroked {
    left: i32,
    right: i32,
    pub(super) strokes: Vec<Vec<(i32, i32)>>,
}

/// Whether this font draws each letter as lines for the tool to follow, not outlines.
pub fn is_single_line(font: &str) -> bool {
    SINGLE_LINE.iter().any(|(name, ..)| *name == font)
}

/// Reads a Hershey font: one letter a line from the space on, each a number, a count of points, then the
/// points as pairs of letters counted from `R`, with ` R` lifting the pen. The first pair is the letter's edges.
pub fn parse_jhf(src: &str) -> Vec<Stroked> {
    src.lines()
        .map(|line| {
            let bytes = line.as_bytes();
            if bytes.len() < 10 {
                return Stroked::default();
            }
            let pair = |i: usize| (bytes[i] as i32 - b'R' as i32, bytes[i + 1] as i32 - b'R' as i32);
            let (left, right) = pair(8);
            let mut strokes = vec![Vec::new()];
            let mut i = 10;
            while i + 1 < bytes.len() {
                if bytes[i] == b' ' && bytes[i + 1] == b'R' {
                    strokes.push(Vec::new());
                } else {
                    let (x, y) = pair(i);
                    // `strokes` starts with one stroke and only grows.
                    strokes.last_mut().unwrap().push((x, -y));
                }
                i += 2;
            }
            strokes.retain(|s| s.len() >= 2);
            Stroked { left, right, strokes }
        })
        .collect()
}

pub fn single_line(
    text: &str,
    height: f64,
    origin: P,
    glyphs: &[Stroked],
    lean: bool,
    style: &TextStyle,
    carets: &mut Vec<Caret>,
) -> Vec<Path> {
    let glyph = |ch: char| (ch as u32).checked_sub(32).and_then(|i| glyphs.get(i as usize)).or_else(|| glyphs.get('?' as usize - 32));
    // The capital's height and the baseline, from the H.
    let (base, top) = glyph('H').map_or((-9, 12), |g| {
        let ys = g.strokes.iter().flatten().map(|p| p.1);
        (ys.clone().min().unwrap_or(-9), ys.max().unwrap_or(12))
    });
    let k = height / ((top - base).max(1) as f64);
    let slant = if lean { SLANT } else { 0.0 };
    let mut paths = Vec::new();
    let mut first = 0;
    for (row, line) in text.split('\n').enumerate() {
        let gaps: f64 = (1..line.chars().count()).map(|i| style.letter_gap(first + i) * height).sum();
        let width: f64 = line.chars().filter_map(glyph).map(|g| (g.right - g.left) as f64 * k * style.spacing).sum::<f64>() + gaps;
        let mut x = line_start(style.align, width);
        let y = -style.line_drop(row, height);
        for (i, ch) in line.chars().enumerate() {
            if i > 0 {
                x += style.letter_gap(first + i) * height;
            }
            let Some(g) = glyph(ch) else { continue };
            carets.push(Caret {
                index: first + i,
                row,
                x: origin[0] + x,
                advance: (g.right - g.left) as f64 * k * style.spacing,
                kern: 0.0,
                base: origin[1] + y,
            });
            for stroke in &g.strokes {
                let pts = stroke
                    .iter()
                    .map(|&(sx, sy)| {
                        let (gx, gy) = ((sx - g.left) as f64 * k, (sy - base) as f64 * k);
                        [origin[0] + x + gx + gy * slant, origin[1] + y + gy]
                    })
                    .collect();
                paths.push(Path::open(pts));
            }
            x += (g.right - g.left) as f64 * k * style.spacing;
        }
        first += line.chars().count() + 1;
    }
    paths
}
