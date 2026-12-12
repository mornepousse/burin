//! Shapes that are alike, and changing them all at once.

use super::{Class, Shapes};
use crate::{Datum, Doc, Prim, Sight, Vector};
use burin_geometry::geom::{self, as_circle, is_rectangle, Path, P};

/// A set of alike shapes on the sheet.
#[derive(Clone, Debug)]
pub struct SimilarGroup {
    pub class: Class,
    pub ids: Vec<u64>,
}

impl Doc {
    /// The shapes that can be picked and are like one of these, within `tol`.
    pub fn shapes_like(&self, seeds: &[Class], tol: f64) -> Vec<u64> {
        let sight = self.sight();
        let like = |v: &Vector| classify(v).is_some_and(|c| seeds.iter().any(|s| s.same_as(&c, tol)));
        self.vectors.iter().filter(|v| sight.can_pick(v) && like(v)).map(|v| v.id()).collect()
    }
}

/// What kind of shape it is and its size, told from its lines.
pub fn classify(v: &Vector) -> Option<Class> {
    if let [only] = v.paths.as_slice() {
        if let Some((_, r)) = as_circle(only) {
            return Some(Class::Circle { d: r * 2.0 });
        }
        if is_rectangle(only) {
            let (lo, hi) = geom::bbox(&v.paths)?;
            return Some(Class::Rectangle { w: hi[0] - lo[0], h: hi[1] - lo[1] });
        }
    }
    let (lo, hi) = geom::bbox(&v.paths)?;
    match v.prim().kind() {
        Prim::Rect { .. } => Some(Class::Rectangle { w: hi[0] - lo[0], h: hi[1] - lo[1] }),
        _ => Some(Class::Other { w: hi[0] - lo[0], h: hi[1] - lo[1] }),
    }
}

impl Shapes {
    /// The shapes that can be picked (those of `layer` only, if given) by kind and size, the
    /// biggest groups first.
    pub fn similar_groups(&self, sight: Sight, tol: f64, layer: Option<usize>) -> Vec<SimilarGroup> {
        let mut groups: Vec<SimilarGroup> = Vec::new();
        for v in self.iter().filter(|v| sight.can_pick(v) && layer.is_none_or(|l| v.layer == l)) {
            let Some(class) = classify(v) else { continue };
            match groups.iter_mut().find(|g| g.class.same_as(&class, tol)) {
                Some(g) => g.ids.push(v.id()),
                None => groups.push(SimilarGroup { class, ids: vec![v.id()] }),
            }
        }
        groups.sort_by_key(|g| std::cmp::Reverse(g.ids.len()));
        groups
    }

    /// Resizes each of these shapes on its own: circles to `d`, the others to `w` by `h`.
    /// A value of `None` leaves that size as it is, or has it follow the other with `in_proportion`.
    /// How many changed.
    pub fn resize_each(
        &mut self,
        ids: &[u64],
        d: Option<f64>,
        w: Option<f64>,
        h: Option<f64>,
        anchor: Datum,
        in_proportion: bool,
    ) -> usize {
        let mut changed = 0;
        for v in self.iter_mut().filter(|v| ids.contains(&v.id())) {
            let Some(class) = classify(v) else { continue };
            let Some((lo, hi)) = geom::bbox(&v.paths) else { continue };
            let at = anchor.of_box(lo, hi);
            if let Class::Circle { d: old } = class {
                let Some(new) = d else { continue };
                let Some((c, _)) = as_circle(&v.paths[0]) else { continue };
                let c = [at[0] + (c[0] - at[0]) * new / old, at[1] + (c[1] - at[1]) * new / old];
                v.paths = vec![Path::closed(geom::circle(c, new / 2.0))];
                v.set_prim(Prim::Circle { c, r: new / 2.0 });
                changed += 1;
                continue;
            }
            if w.is_none() && h.is_none() {
                continue;
            }
            let (old_w, old_h) = (hi[0] - lo[0], hi[1] - lo[1]);
            let sx = w.map_or(1.0, |n| if old_w > 0.0 { n / old_w } else { 1.0 });
            let sy = h.map_or(1.0, |n| if old_h > 0.0 { n / old_h } else { 1.0 });
            let (sx, sy) = match (w, h) {
                (Some(_), None) if in_proportion => (sx, sx),
                (None, Some(_)) if in_proportion => (sy, sy),
                _ => (sx, sy),
            };
            // A rounded corner keeps its radius, unless all of the shape grows or shrinks alike.
            let round = if in_proportion && sx == sy { sx } else { 1.0 };
            let sized = |p: P| [at[0] + (p[0] - at[0]) * sx, at[1] + (p[1] - at[1]) * sy];
            match v.prim().clone() {
                // Still drawn as the rectangle it began as: its rounded corners can stay round.
                Prim::Rect { c, w: pw, h: ph, corner } if v.drawn_as().is_some() => {
                    v.set_prim(Prim::Rect { c: sized(c), w: pw * sx, h: ph * sy, corner: corner * round });
                    v.paths = v.prim().paths();
                }
                _ => v.place(&sized),
            }
            changed += 1;
        }
        changed
    }
}
