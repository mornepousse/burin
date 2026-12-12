//! Smart snapping worked out on the drawing: the points of shapes and of the sheet worth catching,
//! and which of them the pointer, at a spot, catches on. How near counts, and the guides shown, are
//! the interface's.

use crate::{Doc, Vector};
use burin_geometry::geom::{self, P};
pub use points::nearest_on;
use points::{crossing, shape_points};
pub use snap_kind::SnapKind;

mod points;
mod snap_kind;

/// What the pointer caught on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnapHit {
    pub at: P,
    pub kind: SnapKind,
    /// The points it lines up with, across and up.
    pub along: [Option<P>; 2],
}

/// The shapes that can catch the pointer: those shown, without the ones in `skips`.
fn shapes_to_catch<'a>(doc: &'a Doc, skips: &'a [u64]) -> impl Iterator<Item = &'a Vector> + 'a {
    doc.vectors.iter().filter(|v| !skips.contains(&v.id()) && doc.sight().shows(v))
}

/// The points worth catching: the sheet's own, and those of the shapes.
pub fn snap_keys(doc: &Doc, skips: &[u64], long_enough: f64) -> Vec<(P, SnapKind)> {
    // The sheet itself has points worth catching.
    let (jw, jh) = (doc.job.width(), doc.job.height());
    let mut keys: Vec<(P, SnapKind)> = vec![([jw / 2.0, jh / 2.0], SnapKind::Center)];
    for p in [[0.0, 0.0], [jw, 0.0], [jw, jh], [0.0, jh]] {
        keys.push((p, SnapKind::Point));
    }
    for p in [[jw / 2.0, 0.0], [jw, jh / 2.0], [jw / 2.0, jh], [0.0, jh / 2.0]] {
        keys.push((p, SnapKind::Middle));
    }
    for v in shapes_to_catch(doc, skips) {
        keys.extend(shape_points(v, long_enough));
    }
    keys
}

/// The sides of shapes within `reach` of the pointer, each with its shape.
pub fn sides_near(doc: &Doc, skips: &[u64], w: P, reach: f64) -> Vec<(P, P, u64)> {
    let mut near: Vec<(P, P, u64)> = Vec::new();
    for v in shapes_to_catch(doc, skips) {
        for (a, b) in v.paths.iter().flat_map(|p| p.segments()) {
            if geom::dist2_seg(w, a, b) < reach * reach {
                near.push((a, b, v.id()));
                if near.len() >= 256 {
                    break;
                }
            }
        }
    }
    near
}

/// What the pointer catches on when shapes don't catch: the guides alone.
pub fn guides_alone(w: P, guide: [Option<f64>; 2], slant: Option<P>) -> Option<SnapHit> {
    if guide == [None, None] {
        return slant.map(|at| SnapHit { at, kind: SnapKind::Guide, along: [None, None] });
    }
    (guide[0].is_some() || guide[1].is_some()).then(|| SnapHit {
        at: [guide[0].unwrap_or(w[0]), guide[1].unwrap_or(w[1])],
        kind: SnapKind::Guide,
        along: [None, None],
    })
}

/// The nearest of the points of these kinds within reach of the pointer.
pub fn nearest_key(keys: &[(P, SnapKind)], w: P, kinds: &[SnapKind], within: f64) -> Option<SnapHit> {
    let gap = |p: P| (p[0] - w[0]).hypot(p[1] - w[1]);
    keys.iter().filter(|(p, k)| kinds.contains(k) && gap(*p) < within).min_by(|a, b| gap(a.0).total_cmp(&gap(b.0))).map(|(p, k)| SnapHit {
        at: *p,
        kind: *k,
        along: [None, None],
    })
}

/// Where two sides of different shapes cross, nearest the pointer and within its reach.
pub fn nearest_crossing(near: &[(P, P, u64)], w: P, reach: f64) -> Option<P> {
    let gap = |p: P| (p[0] - w[0]).hypot(p[1] - w[1]);
    let mut cross: Option<P> = None;
    for (i, a) in near.iter().enumerate() {
        for b in &near[i + 1..] {
            if a.2 != b.2 {
                if let Some(c) = crossing((a.0, a.1), (b.0, b.1)) {
                    if gap(c) < reach && cross.is_none_or(|old| gap(c) < gap(old)) {
                        cross = Some(c);
                    }
                }
            }
        }
    }
    cross
}

/// The pointer held on a guide, or lined up with points elsewhere, on each axis.
pub fn lined_up(keys: &[(P, SnapKind)], w: P, tight: f64, guide: [Option<f64>; 2]) -> Option<SnapHit> {
    // Lining up with points elsewhere: the extensions that aren't drawn.
    let mut along: [Option<P>; 2] = [None, None];
    for axis in 0..2 {
        if guide[axis].is_some() {
            continue;
        }
        along[axis] = keys
            .iter()
            .filter(|(p, k)| matches!(k, SnapKind::Point | SnapKind::Center) && (p[axis] - w[axis]).abs() < tight)
            .min_by(|a, b| (a.0[axis] - w[axis]).abs().total_cmp(&(b.0[axis] - w[axis]).abs()))
            .map(|(p, _)| *p);
    }
    let aligned = along[0].is_some() || along[1].is_some();
    if aligned || guide[0].is_some() || guide[1].is_some() {
        let at = [guide[0].or(along[0].map(|p| p[0])).unwrap_or(w[0]), guide[1].or(along[1].map(|p| p[1])).unwrap_or(w[1])];
        let kind = if guide[0].is_some() || guide[1].is_some() { SnapKind::Guide } else { SnapKind::Aligned };
        return Some(SnapHit { at, kind, along });
    }
    None
}
