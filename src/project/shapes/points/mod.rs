//! The points of a shape's line, changed one by one: which can be picked, moving them, adding and
//! taking some away, what kind they are, and what becomes of the line between them.

use super::Shapes;
use crate::geometry::bezier::{self, Anchor, Kind};
use crate::geometry::geom::P;
use crate::project::{Doc, Prim, Vector};

mod curves;
mod cutting;
mod part;
mod stretch;

pub use cutting::Cut;
pub use part::{Part, PartsChanged};
pub use stretch::Stretch;

impl Vector {
    /// The points of the shape's line that can be picked one by one: a curve's anchors, or the points
    /// of a plain line, which are corners. None for a shape of several lines, a group, a text or a code.
    pub fn anchors(&self) -> Option<(Vec<Anchor>, bool)> {
        match (&self.prim, &self.paths[..]) {
            (Prim::Bezier { anchors, closed }, _) => Some((anchors.clone(), *closed)),
            (_, [line]) if self.is_plain_line() => Some((line.pts.iter().map(|p| Anchor::corner(*p)).collect(), line.closed)),
            _ => None,
        }
    }

    fn is_plain_line(&self) -> bool {
        self.paths.len() == 1
            && self.members.is_empty()
            && self.dimension.is_none()
            && self.on_curve.is_none()
            && !matches!(self.prim, Prim::Bezier { .. })
            && !self.prim.is_words()
    }

    /// Makes the shape the curve through these points.
    pub fn set_curve(&mut self, anchors: Vec<Anchor>, closed: bool) {
        self.prim = Prim::Bezier { anchors, closed };
        self.paths = self.prim.paths();
    }

    /// Moves some of the points by `d`, a curve's handles with them.
    fn move_points(&mut self, which: &[usize], d: P) {
        if let Prim::Bezier { anchors, closed } = &mut self.prim {
            for k in which {
                let a = anchors[*k];
                bezier::drag(&mut anchors[*k], 0, [a.at[0] + d[0], a.at[1] + d[1]], false);
            }
            bezier::refresh_smart(anchors, *closed);
            self.paths = self.prim.paths();
        } else {
            for k in which {
                let p = &mut self.paths[0].pts[*k];
                *p = [p[0] + d[0], p[1] + d[1]];
            }
            self.prim = Prim::Free;
        }
    }

    /// Makes some of the points this kind.
    fn set_point_kind(&mut self, which: &[usize], kind: Kind) {
        // A plain line becomes a curve first, its points corners.
        if let Some((anchors, closed)) = self.anchors() {
            self.prim = Prim::Bezier { anchors, closed };
        }
        if let Prim::Bezier { anchors, closed } = &mut self.prim {
            for k in which {
                bezier::set_kind(anchors, *closed, *k, kind);
            }
            bezier::refresh_smart(anchors, *closed);
        }
        self.paths = self.prim.paths();
    }

    /// Takes points away, the last first; the curve is fitted again where they were, a plain line
    /// stays straight there. How many went: a line keeps two points at least, a loop three.
    fn remove_points(&mut self, last_first: &[usize]) -> usize {
        if let Prim::Bezier { anchors, closed } = &mut self.prim {
            let gone = last_first.iter().filter(|k| bezier::remove(anchors, *closed, **k)).count();
            bezier::refresh_smart(anchors, *closed);
            self.paths = self.prim.paths();
            return gone;
        }
        let least = if self.paths[0].closed { 3 } else { 2 };
        let mut gone = 0;
        for k in last_first {
            if self.paths[0].pts.len() > least {
                self.paths[0].pts.remove(*k);
                gone += 1;
            }
        }
        self.prim = Prim::Free;
        gone
    }
}

impl Doc {
    /// Whether a drawing rule speaks of this shape.
    pub fn has_rules(&self, id: u64) -> bool {
        self.constraints.iter().any(|c| c.items.iter().any(|e| e.vector() == id))
    }

    /// How many points of a shape can be picked. A plain line held by drawing rules has none: its
    /// points are moved one by one, with the rules.
    pub fn points_to_pick(&self, v: &Vector) -> usize {
        match &v.prim {
            Prim::Bezier { anchors, .. } => anchors.len(),
            _ if v.is_plain_line() && !self.has_rules(v.id) => v.paths[0].pts.len(),
            _ => 0,
        }
    }

    /// The places of the points of this shape that can be picked, in order.
    pub fn places_to_pick<'a>(&self, v: &'a Vector) -> impl Iterator<Item = P> + 'a {
        let plain = if matches!(v.prim, Prim::Bezier { .. }) || self.points_to_pick(v) == 0 { &[][..] } else { &v.paths[0].pts[..] };
        let anchors = if let Prim::Bezier { anchors, .. } = &v.prim { &anchors[..] } else { &[][..] };
        anchors.iter().map(|a| a.at).chain(plain.iter().copied())
    }

    /// What these shapes were drawn with no longer applies: their lines have been changed by hand.
    pub fn forget_how_drawn(&mut self, ids: &[u64]) {
        for id in ids {
            self.shape_formulas.remove(id);
        }
        self.fillets.retain(|m| !ids.contains(&m.vector));
    }
}

/// Points picked on several shapes, each as its shape and its number on the line.
impl Shapes {
    /// The kind these points share, or None when they differ or there is none.
    pub fn kind_of_points(&self, picked: &[(u64, usize)]) -> Option<Kind> {
        let mut kinds = picked.iter().filter_map(|(id, k)| match &self.iter().find(|v| v.id == *id)?.prim {
            Prim::Bezier { anchors, .. } => Some(anchors[*k].kind()),
            _ => Some(Kind::Sharp),
        });
        let first = kinds.next()?;
        kinds.all(|k| k == first).then_some(first)
    }

    /// Makes all these points this kind.
    pub fn set_point_kind(&mut self, picked: &[(u64, usize)], kind: Kind) {
        for (v, mine) in self.with_points(picked) {
            v.set_point_kind(&mine, kind);
        }
    }

    /// Moves these points by `d`, a curve's handles with them.
    pub fn move_points(&mut self, picked: &[(u64, usize)], d: P) {
        for (v, mine) in self.with_points(picked) {
            v.move_points(&mine, d);
        }
    }

    /// The shapes these points are on, each with the numbers of its own.
    fn with_points<'a>(&'a mut self, picked: &'a [(u64, usize)]) -> impl Iterator<Item = (&'a mut Vector, Vec<usize>)> {
        self.iter_mut().filter_map(|v| {
            let mine: Vec<usize> = picked.iter().filter(|n| n.0 == v.id).map(|n| n.1).collect();
            (!mine.is_empty()).then_some((v, mine))
        })
    }

    /// Takes these points away. How many went, and how many the lines couldn't do without.
    pub fn remove_points(&mut self, picked: &[(u64, usize)]) -> (usize, usize) {
        let (mut gone, mut kept) = (0, 0);
        let mut ids: Vec<u64> = picked.iter().map(|n| n.0).collect();
        ids.dedup();
        for id in ids {
            let mut mine: Vec<usize> = picked.iter().filter(|n| n.0 == id).map(|n| n.1).collect();
            mine.sort_unstable_by(|a, b| b.cmp(a));
            let Some(v) = self.iter_mut().find(|v| v.id == id) else { continue };
            let went = v.remove_points(&mine);
            gone += went;
            kept += mine.len() - went;
        }
        (gone, kept)
    }

    /// Puts a point on a curve, part `t` of the way along its piece `i`: the curve keeps its shape.
    /// The point's number.
    pub fn add_point(&mut self, id: u64, i: usize, t: f64) -> Option<usize> {
        let v = self.iter_mut().find(|v| v.id == id)?;
        let Prim::Bezier { anchors, closed } = &mut v.prim else { return None };
        let k = bezier::insert(anchors, *closed, i, t)?;
        v.paths = v.prim.paths();
        Some(k)
    }
}

/// The place on these curves nearest to `at`, no farther than `reach`: the shape, the piece of it, and
/// how far along that.
pub fn nearest_on_curves<'a>(curves: impl Iterator<Item = &'a Vector>, at: P, reach: f64) -> Option<(u64, usize, f64)> {
    let mut best: Option<(f64, u64, usize, f64)> = None;
    for v in curves {
        if let Prim::Bezier { anchors, closed } = &v.prim {
            if let Some((i, t, _, d)) = bezier::nearest(anchors, *closed, at) {
                if d <= reach && best.is_none_or(|b| d < b.0) {
                    best = Some((d, v.id, i, t));
                }
            }
        }
    }
    best.map(|(_, id, i, t)| (id, i, t))
}
