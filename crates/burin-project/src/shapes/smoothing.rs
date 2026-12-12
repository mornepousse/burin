//! Shapes smoothed: fewer points, curves where short straight lines stood for them.

use super::joined_shapes;
use crate::{Doc, Prim, Vector};
use burin_geometry::fit::{fitted, gap, FitHow, FitKind, Fitted, Whole};
use burin_geometry::geom::{Path, P};

/// What smoothing some shapes would make.
#[derive(Default)]
pub struct Smoothing {
    /// Each shape it makes, with the numbers of those it is made of.
    pub shapes: Vec<(Vec<u64>, Vector)>,
    /// How many of some shapes it changes nothing in.
    pub left: usize,
    /// How many points those it changes had, and would have.
    pub before: usize,
    pub after: usize,
    /// The most the new lines stray from the old ones.
    pub gap: f64,
}

impl Smoothing {
    /// What smoothing these shapes would make, joining those whose ends meet if `join`.
    pub fn of(doc: &Doc, chosen: &[&Vector], how: FitHow, join: bool) -> Smoothing {
        let usable: Vec<&Vector> = chosen.iter().copied().filter(|v| !doc.has_rules(v.id()) && can_smooth(v)).collect();
        let mut out = Smoothing { left: chosen.len() - usable.len(), ..Smoothing::default() };
        let shapes = if join { joined_shapes(&usable, how.tol) } else { usable.iter().map(|v| (vec![v.id()], (*v).clone())).collect() };
        for (from, shape) in shapes {
            let points = |v: &Vector| v.paths.iter().map(|p| p.pts.len()).sum::<usize>();
            match smoothed(&shape, how) {
                Some(new) => {
                    out.before += points(&shape);
                    out.after += new.points;
                    out.gap = out.gap.max(new.gap);
                    out.shapes.push((from, new.shape));
                }
                // Joined, if nothing more.
                None if from.len() > 1 => {
                    let before: usize = chosen.iter().filter(|v| from.contains(&v.id())).map(|v| points(v)).sum();
                    out.before += before;
                    out.after += points(&shape);
                    out.shapes.push((from, shape));
                }
                None => out.left += 1,
            }
        }
        out
    }

    /// The points by which the new shapes are edited.
    pub fn anchors(&self) -> Vec<P> {
        let mut out = Vec::new();
        for (_, v) in &self.shapes {
            v.each(&mut |m| {
                if let Prim::Bezier { anchors, .. } = m.prim() {
                    out.extend(anchors.iter().map(|a| a.at));
                }
            });
        }
        out
    }
}

impl Doc {
    /// Puts these lines, each a shape of its own, in the place of shapes; they stay in the piece
    /// those were all in. The lines' numbers.
    pub fn put_lines_instead(&mut self, of: &[u64], lines: Vec<Path>) -> Vec<u64> {
        let piece = self.vectors.shared_piece(of);
        self.vectors.retain(|v| !of.contains(&v.id()));
        let mut made = Vec::new();
        for line in lines {
            let id = self.add_vector(vec![line], Prim::Free);
            self.vectors.put_in_piece(&[id], piece);
            made.push(id);
        }
        made
    }

    /// Puts a shape in the place of those it is made of: it goes by the first one's number, so it
    /// stays in the toolpaths they are in.
    pub fn replace_shapes(&mut self, from: &[u64], shape: Vector) {
        let id = shape.id();
        let gone = |v: u64| from.contains(&v) && v != id;
        if let Some(v) = self.vectors.iter_mut().find(|v| v.id() == id) {
            *v = shape;
        }
        self.vectors.retain(|v| !gone(v.id()));
        for t in &mut self.toolpaths {
            if t.op.source.iter().any(|v| gone(*v)) {
                let here = t.op.source.iter().position(|v| from.contains(v)).unwrap_or(0);
                t.op.source.retain(|v| !from.contains(v));
                t.op.source.insert(here.min(t.op.source.len()), id);
            }
        }
        self.forget_how_drawn(from);
    }
}

/// A shape smoothed, how many points it is edited by, and how far it strays from what it was.
struct Smoothed {
    shape: Vector,
    points: usize,
    gap: f64,
}

/// Whether a shape is lines that may be smoothed: shapes drawn as what they are (a circle, a
/// rectangle, a text) already are just right.
fn can_smooth(v: &Vector) -> bool {
    if v.is_group() {
        return v.members.iter().any(can_smooth);
    }
    v.dimension.is_none() && v.on_curve.is_none() && matches!(v.prim(), Prim::Free | Prim::Bezier { .. } | Prim::Arc { .. })
}

/// The shape smoothed; none when that changes nothing.
fn smoothed(v: &Vector, how: FitHow) -> Option<Smoothed> {
    if v.is_group() {
        return group_smoothed(v, how);
    }
    if !can_smooth(v) || matches!(v.prim(), Prim::Arc { .. }) {
        return None;
    }
    let fits: Vec<Fitted> = v.paths.iter().map(|p| fitted(p, how)).collect();
    let had = match v.prim() {
        Prim::Bezier { anchors, .. } => anchors.len(),
        _ => v.paths.iter().map(|p| p.pts.len()).sum(),
    };
    let points = fits.iter().map(Fitted::count).sum();
    if points >= had {
        return None;
    }
    let paths: Vec<Path> = fits.iter().map(Fitted::path).collect();
    let gap = paths.iter().zip(&v.paths).map(|(a, b)| gap(a, b)).fold(0.0, f64::max);
    let prim = match &fits[..] {
        [only] if how.kind != FitKind::Lines => prim_of(only),
        _ => Prim::Free,
    };
    Some(Smoothed {
        shape: {
            let mut v = v.clone();
            v.paths = paths;
            v.set_prim(prim);
            v
        },
        points,
        gap,
    })
}

/// A group with each of its shapes smoothed.
fn group_smoothed(v: &Vector, how: FitHow) -> Option<Smoothed> {
    let mut members = v.members_now()?;
    let (mut points, mut far, mut some) = (0, 0.0_f64, false);
    for m in &mut members {
        match smoothed(m, how) {
            Some(new) => {
                *m = new.shape;
                (points, far, some) = (points + new.points, far.max(new.gap), true);
            }
            None => points += m.paths.iter().map(|p| p.pts.len()).sum::<usize>(),
        }
    }
    let mut shape = v.clone();
    shape.members = members;
    shape.refresh_group_paths();
    some.then_some(Smoothed { shape, points, gap: far })
}

/// What a fitted line is to edit: a circle, an arc, or a curve with points.
fn prim_of(f: &Fitted) -> Prim {
    match f.whole {
        Some(Whole::Circle(c)) => Prim::Circle { c: c.c, r: c.r },
        Some(Whole::Arc { circle, start, sweep }) => Prim::Arc { c: circle.c, r: circle.r, start, sweep },
        None => Prim::Bezier { anchors: f.anchors.clone(), closed: f.closed },
    }
}
