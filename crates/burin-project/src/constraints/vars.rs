//! The drawing as the solver sees it: the points and radii the rules can move, and the moves made on them.

use super::body::{arc_fit, body_of, Body};
use super::constraint::Constraint;
use super::kind::Kind;
use super::solver::Pins;
use crate::{Doc, Elem, Vector};
use burin_geometry::geom::{self, as_circle, P};
use std::collections::HashMap;

/// Stands where a path's number goes in a point's key, for the centre of a round shape.
pub(crate) const CENTRE: usize = usize::MAX;

/// Stands where a path's number goes in a point's key, for the sheet's corners.
const SHEET_PATH: usize = usize::MAX - 1;

pub type Key = (u64, usize, usize);

/// The drawing, reduced to the points and radii the rules can move.
#[derive(Clone)]
pub(crate) struct Vars {
    pub pts: Vec<P>,
    pub free: Vec<f64>,
    pub index: HashMap<Key, usize>,
    pub radius: HashMap<u64, (f64, f64)>,
    /// The ends of arcs, which must stay on their circle.
    pub arc_ends: Vec<(u64, usize)>,
}

impl Vars {
    pub fn point(&self, e: Elem) -> Option<usize> {
        match e {
            Elem::Node { v, path, node } => self.index.get(&(v, path, node)).copied(),
            Elem::Centre { v } | Elem::Round { v } => self.index.get(&(v, CENTRE, 0)).copied(),
            Elem::SheetCorner { corner } => self.index.get(&(crate::elem::SHEET, SHEET_PATH, corner)).copied(),
            Elem::Seg { .. } | Elem::SheetEdge { .. } => None,
        }
    }

    pub fn seg(&self, e: Elem, doc: &Doc) -> Option<(usize, usize)> {
        if let Elem::SheetEdge { side } = e {
            let at = |c: usize| self.index.get(&(crate::elem::SHEET, SHEET_PATH, c)).copied();
            return Some((at(side % 4)?, at((side + 1) % 4)?));
        }
        let Elem::Seg { v, path, seg } = e else { return None };
        let p = doc.vectors.iter().find(|x| x.id() == v)?.paths.get(path)?;
        let n = p.pts.len();
        if seg >= p.segments().count() {
            return None;
        }
        Some((*self.index.get(&(v, path, seg))?, *self.index.get(&(v, path, (seg + 1) % n))?))
    }

    pub fn shift(&mut self, i: usize, d: P) {
        self.pts[i][0] += d[0] * self.free[i];
        self.pts[i][1] += d[1] * self.free[i];
    }

    /// Takes in one shape under a rule: its centre and radius, or its points, each free to move unless pinned.
    fn add_shape(&mut self, v: &Vector, pins: &Pins) {
        let x = self;
        let id = v.id();
        let pinned = pins.vectors.contains(&id);
        match body_of(v) {
            Body::Round => {
                let Some((c, r)) = as_circle(&v.paths[0]) else { return };
                x.index.insert((id, CENTRE, 0), x.pts.len());
                x.pts.push(c);
                x.free.push(if pinned { 0.0 } else { 1.0 });
                x.radius.insert(id, (r, if pinned { 0.0 } else { 1.0 }));
            }
            Body::Arc => {
                let Some((c, r)) = arc_fit(v) else { return };
                x.index.insert((id, CENTRE, 0), x.pts.len());
                x.pts.push(c);
                x.free.push(if pinned { 0.0 } else { 1.0 });
                x.radius.insert(id, (r, if pinned { 0.0 } else { 1.0 }));
                for (pi, path) in v.paths.iter().enumerate() {
                    for ni in [0, path.pts.len() - 1] {
                        let i = x.pts.len();
                        x.index.insert((id, pi, ni), i);
                        x.pts.push(path.pts[ni]);
                        let held = pinned || pins.node == Some((id, pi, ni)) || pins.also.contains(&(id, pi, ni));
                        x.free.push(if held { 0.0 } else { 1.0 });
                        x.arc_ends.push((id, i));
                    }
                }
            }
            Body::Rigid => {
                let (lo, hi) = geom::bbox(&v.paths).unwrap_or(([0.0, 0.0], [0.0, 0.0]));
                x.index.insert((id, CENTRE, 0), x.pts.len());
                x.pts.push([(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0]);
                x.free.push(if pinned { 0.0 } else { 1.0 });
            }
            Body::Nodes => {
                for (pi, path) in v.paths.iter().enumerate() {
                    for (ni, p) in path.pts.iter().enumerate() {
                        x.index.insert((id, pi, ni), x.pts.len());
                        x.pts.push(*p);
                        let held = pinned || pins.node == Some((id, pi, ni)) || pins.also.contains(&(id, pi, ni));
                        x.free.push(if held { 0.0 } else { 1.0 });
                    }
                }
            }
        }
    }
}

pub(crate) fn build_vars(doc: &Doc, rules: &[Constraint], pins: &Pins, snap_fixed: bool) -> Vars {
    let mut x = Vars { pts: Vec::new(), free: Vec::new(), index: HashMap::new(), radius: HashMap::new(), arc_ends: Vec::new() };
    let mut involved: Vec<u64> = rules.iter().flat_map(|c| c.items.iter().map(|e| e.vector())).collect();
    involved.sort_unstable();
    involved.dedup();
    for id in involved {
        let Some(v) = doc.vectors.iter().find(|v| v.id() == id) else { continue };
        x.add_shape(v, pins);
    }
    // The sheet's corners, which the rules measure from but never move.
    if rules.iter().any(|c| c.items.iter().any(|e| e.on_sheet())) {
        for (i, p) in crate::elem::sheet_corners(doc).into_iter().enumerate() {
            x.index.insert((crate::elem::SHEET, SHEET_PATH, i), x.pts.len());
            x.pts.push(p);
            x.free.push(0.0);
        }
    }
    for c in rules.iter().filter(|c| c.kind == Kind::Fixed) {
        if let Some(p) = x.point(c.items[0]) {
            x.free[p] = 0.0;
            if snap_fixed {
                x.pts[p] = c.at;
            }
        }
    }
    x
}

pub(crate) fn rotate_seg(x: &mut Vars, seg: (usize, usize), angle: f64) {
    let (a, b) = seg;
    let (fa, fb) = (x.free[a], x.free[b]);
    if fa + fb == 0.0 {
        return;
    }
    // Turn about the end that can't move, otherwise about the middle.
    let pivot = if fa == 0.0 {
        x.pts[a]
    } else if fb == 0.0 {
        x.pts[b]
    } else {
        [(x.pts[a][0] + x.pts[b][0]) / 2.0, (x.pts[a][1] + x.pts[b][1]) / 2.0]
    };
    let (s, k) = angle.sin_cos();
    for i in [a, b] {
        let (dx, dy) = (x.pts[i][0] - pivot[0], x.pts[i][1] - pivot[1]);
        x.pts[i] = if x.free[i] > 0.0 { [pivot[0] + dx * k - dy * s, pivot[1] + dx * s + dy * k] } else { x.pts[i] };
    }
}

pub(crate) fn seg_angle(x: &Vars, seg: (usize, usize)) -> f64 {
    let (a, b) = (x.pts[seg.0], x.pts[seg.1]);
    (b[1] - a[1]).atan2(b[0] - a[0])
}

pub(crate) fn seg_len(x: &Vars, seg: (usize, usize)) -> f64 {
    let (a, b) = (x.pts[seg.0], x.pts[seg.1]);
    (b[0] - a[0]).hypot(b[1] - a[1])
}

pub(crate) fn set_len(x: &mut Vars, seg: (usize, usize), len: f64) {
    let (a, b) = seg;
    let (pa, pb) = (x.pts[a], x.pts[b]);
    let now = (pb[0] - pa[0]).hypot(pb[1] - pa[1]).max(geom::NIL);
    let (ux, uy) = ((pb[0] - pa[0]) / now, (pb[1] - pa[1]) / now);
    let err = len - now;
    let total = x.free[a] + x.free[b];
    if total == 0.0 {
        return;
    }
    let (ka, kb) = (x.free[a] / total, x.free[b] / total);
    x.pts[a] = [pa[0] - ux * err * ka, pa[1] - uy * err * ka];
    x.pts[b] = [pb[0] + ux * err * kb, pb[1] + uy * err * kb];
}

/// Distance between two points to a target: moves them along the line between them.
pub fn pull(x: &mut Vars, a: usize, b: usize, target: f64) {
    let (pa, pb) = (x.pts[a], x.pts[b]);
    let d = (pb[0] - pa[0]).hypot(pb[1] - pa[1]);
    let total = x.free[a] + x.free[b];
    if total == 0.0 {
        return;
    }
    let (ux, uy) = if d > geom::NIL { ((pb[0] - pa[0]) / d, (pb[1] - pa[1]) / d) } else { (1.0, 0.0) };
    let err = d - target;
    x.shift(a, [ux * err / total, uy * err / total]);
    x.shift(b, [-ux * err / total, -uy * err / total]);
}

/// Where a fillet's far end belongs: at a set place measured along and across the edge before it.
pub(crate) fn keep_target(x: &Vars, start: usize, edge: usize, offset: P) -> P {
    let (s, e) = (x.pts[start], x.pts[edge]);
    let len = (s[0] - e[0]).hypot(s[1] - e[1]).max(geom::NIL);
    let (ux, uy) = ((s[0] - e[0]) / len, (s[1] - e[1]) / len);
    [s[0] + ux * offset[0] - uy * offset[1], s[1] + uy * offset[0] + ux * offset[1]]
}

/// Moves a point and a line so the point sits `target` from the line, on the side it is on.
pub(crate) fn to_line(x: &mut Vars, p: usize, seg: (usize, usize), target: f64) {
    let (gap, n) = line_gap(x, seg, x.pts[p]);
    let side = if gap >= 0.0 { 1.0 } else { -1.0 };
    let err = gap - side * target;
    let total = x.free[p] + (x.free[seg.0] + x.free[seg.1]) / 2.0;
    if total > 0.0 {
        let d = err / total;
        x.shift(p, [-n[0] * d, -n[1] * d]);
        x.shift(seg.0, [n[0] * d, n[1] * d]);
        x.shift(seg.1, [n[0] * d, n[1] * d]);
    }
}

/// Signed distance from a line to a point, and the line's unit normal.
pub(crate) fn line_gap(x: &Vars, seg: (usize, usize), p: P) -> (f64, P) {
    let (a, b) = (x.pts[seg.0], x.pts[seg.1]);
    let l = (b[0] - a[0]).hypot(b[1] - a[1]).max(geom::NIL);
    let n = [-(b[1] - a[1]) / l, (b[0] - a[0]) / l];
    ((p[0] - a[0]) * n[0] + (p[1] - a[1]) * n[1], n)
}
