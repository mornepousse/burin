//! The outlines of a text's letters, from a TrueType font.

use super::{line_start, Caret, TextStyle, SLANT};
use crate::geom::{Path, P};
use ab_glyph::{Font, OutlineCurve};

pub(super) fn outlines(
    text: &str,
    height: f64,
    origin: P,
    font: &impl Font,
    lean: bool,
    style: &TextStyle,
    carets: &mut Vec<Caret>,
) -> Vec<Path> {
    let cap = font
        .outline(font.glyph_id('H'))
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
        .max(1.0);
    let k = height / cap;
    let slant = if lean { SLANT } else { 0.0 };
    let mut paths = Vec::new();
    let mut first = 0;
    for (row, line) in text.split('\n').enumerate() {
        // Each letter's place: its width times the spacing asked for, with the font's own kerning between
        // pairs, and any space added by clicking between the letters.
        let ids: Vec<_> = line.chars().map(|ch| font.glyph_id(ch)).collect();
        let mut places = Vec::with_capacity(ids.len());
        let mut kerns = Vec::with_capacity(ids.len());
        let mut caret = 0.0;
        for (i, id) in ids.iter().enumerate() {
            let mut kern = 0.0;
            if i > 0 {
                kern = font.kern_unscaled(ids[i - 1], *id) as f64 * k;
                caret += kern + style.letter_gap(first + i) * height;
            }
            places.push(caret);
            kerns.push(kern);
            caret += font.h_advance_unscaled(*id) as f64 * k * style.spacing;
        }
        let width = caret;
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
                    match curve {
                        OutlineCurve::Line(_, b) => {
                            pts.push(map(*b));
                            last = Some(*b);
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
                            last = Some(*b);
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
                            last = Some(*b);
                        }
                    }
                }
                if pts.len() >= 3 {
                    paths.push(Path::closed(pts));
                }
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
