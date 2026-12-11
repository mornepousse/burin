//! The outlines of a text's letters, from a TrueType font.

use super::kerning::Kerning;
use super::{line_start, Caret, TextStyle, SLANT};
use crate::geometry::geom::{Path, P};
use ab_glyph::{Font, OutlineCurve};

/// Where the letters of one line go: each letter's glyph, where it starts across from the line's
/// start, the font's kerning before it, and the line's whole width.
struct LineLayout {
    ids: Vec<ab_glyph::GlyphId>,
    places: Vec<f64>,
    kerns: Vec<f64>,
    width: f64,
}

/// A font's face as a text asks for it: with its kerning if it wants it, and leaned when its italic
/// has to be made.
pub(super) struct FaceToDraw<'a, F> {
    pub(super) font: &'a F,
    pub(super) kerning: Option<Kerning<'a>>,
    pub(super) lean: bool,
}

pub(super) fn outlines(
    text: &str,
    height: f64,
    origin: P,
    face: &FaceToDraw<impl Font>,
    style: &TextStyle,
    carets: &mut Vec<Caret>,
) -> Vec<Path> {
    let FaceToDraw { font, kerning, lean } = face;
    let (font, kerning) = (*font, kerning.as_ref());
    let k = height / cap_height(font);
    let slant = if *lean { SLANT } else { 0.0 };
    let mut paths = Vec::new();
    let mut first = 0;
    for (row, line) in text.split('\n').enumerate() {
        let LineLayout { ids, places, kerns, width } = line_layout(line, first, font, kerning, k, height, style);
        let start = line_start(style.align, width);
        let y = -style.line_drop(row, height);
        for (i, id) in ids.iter().enumerate() {
            carets.push(Caret {
                index: first + i,
                row,
                x: origin[0] + start + places[i],
                advance: font.h_advance_unscaled(*id) as f64 * k * style.spacing,
                kern: kerns[i],
                base: origin[1] + y,
            });
        }
        first += line.chars().count() + 1;
        for (ch, place) in line.chars().zip(places) {
            let x = start + place;
            let id = font.glyph_id(ch);
            if let Some(outline) = font.outline(id) {
                let map = |p: ab_glyph::Point| {
                    let (gx, gy) = (p.x as f64 * k, p.y as f64 * k);
                    [origin[0] + x + gx + gy * slant, origin[1] + y + gy]
                };
                glyph_paths(&outline, &map, &mut paths);
            }
        }
    }
    // Font outlines repeat their first point at the end.
    for p in &mut paths {
        if p.pts.len() > 3 && p.pts.first() == p.pts.last() {
            p.pts.pop();
        }
    }
    paths
}

/// The height of the font's capital H, in the font's units.
fn cap_height(font: &impl Font) -> f64 {
    font.outline(font.glyph_id('H'))
        .map(|o| {
            let ys = o.curves.iter().flat_map(|c| match c {
                OutlineCurve::Line(a, b) => vec![a.y, b.y],
                OutlineCurve::Quad(a, c, b) => vec![a.y, c.y, b.y],
                OutlineCurve::Cubic(a, c, d, b) => vec![a.y, c.y, d.y, b.y],
            });
            let (lo, hi) = ys.fold((f32::MAX, f32::MIN), |(l, h), y| (l.min(y), h.max(y)));
            (hi - lo) as f64
        })
        .unwrap_or(700.0)
        .max(1.0)
}

/// Each letter's place in a line: its width times the spacing asked for, with the font's own kerning between
/// pairs (from `kerning`, or the table old fonts have), and any space added by clicking between the letters. `first` is the line's first
/// letter's place in the whole text, `k` the size of one font unit.
fn line_layout(
    line: &str,
    first: usize,
    font: &impl Font,
    kerning: Option<&Kerning>,
    k: f64,
    height: f64,
    style: &TextStyle,
) -> LineLayout {
    let ids: Vec<_> = line.chars().map(|ch| font.glyph_id(ch)).collect();
    let mut places = Vec::with_capacity(ids.len());
    let mut kerns = Vec::with_capacity(ids.len());
    let mut caret = 0.0;
    for (i, id) in ids.iter().enumerate() {
        let mut kern = 0.0;
        if i > 0 {
            kern = kerning.map_or_else(|| font.kern_unscaled(ids[i - 1], *id) as f64, |pairs| pairs.between(ids[i - 1], *id)) * k;
            caret += kern + style.letter_gap(first + i) * height;
        }
        places.push(caret);
        kerns.push(kern);
        caret += font.h_advance_unscaled(*id) as f64 * k * style.spacing;
    }
    LineLayout { ids, places, kerns, width: caret }
}

/// A letter's outline as closed paths, its curves followed in short steps; `map` puts a point of
/// the font where it goes in the text.
fn glyph_paths(outline: &ab_glyph::Outline, map: &impl Fn(ab_glyph::Point) -> P, paths: &mut Vec<Path>) {
    let mut pts: Vec<P> = Vec::new();
    let mut last: Option<ab_glyph::Point> = None;
    for curve in &outline.curves {
        let first = match curve {
            OutlineCurve::Line(a, _) | OutlineCurve::Quad(a, _, _) | OutlineCurve::Cubic(a, _, _, _) => *a,
        };
        if last.is_none_or(|l| (l.x - first.x).abs() + (l.y - first.y).abs() > 0.01) {
            if pts.len() >= 3 {
                paths.push(Path::closed(std::mem::take(&mut pts)));
            }
            pts.clear();
            pts.push(map(first));
        }
        last = Some(curve_points(curve, map, &mut pts));
    }
    if pts.len() >= 3 {
        paths.push(Path::closed(pts));
    }
}

/// Adds the points of one piece of an outline after its first; gives the piece's end.
fn curve_points(curve: &OutlineCurve, map: &impl Fn(ab_glyph::Point) -> P, pts: &mut Vec<P>) -> ab_glyph::Point {
    match curve {
        OutlineCurve::Line(_, b) => {
            pts.push(map(*b));
            *b
        }
        OutlineCurve::Quad(a, c, b) => {
            for s in 1..=8 {
                let t = s as f32 / 8.0;
                let u = 1.0 - t;
                pts.push(map(ab_glyph::point(
                    u * u * a.x + 2.0 * u * t * c.x + t * t * b.x,
                    u * u * a.y + 2.0 * u * t * c.y + t * t * b.y,
                )));
            }
            *b
        }
        OutlineCurve::Cubic(a, c, d, b) => {
            for s in 1..=10 {
                let t = s as f32 / 10.0;
                let u = 1.0 - t;
                pts.push(map(ab_glyph::point(
                    u * u * u * a.x + 3.0 * u * u * t * c.x + 3.0 * u * t * t * d.x + t * t * t * b.x,
                    u * u * u * a.y + 3.0 * u * u * t * c.y + 3.0 * u * t * t * d.y + t * t * t * b.y,
                )));
            }
            *b
        }
    }
}
