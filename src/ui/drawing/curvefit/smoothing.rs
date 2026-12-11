//! What smoothing makes of the chosen shapes, shown first, then put in their place.

use super::state::Preview;
use crate::fit::{fitted, gap, FitHow, FitKind, Fitted, Whole};
use crate::geom::{Path, P};
use crate::project::shapes::joined_shapes;
use crate::project::{Prim, Units, Vector};
use crate::ui::app::*;

/// What smoothing the chosen shapes would make.
#[derive(Default)]
pub(in crate::ui::drawing) struct Smoothing {
    /// Each shape it makes, with the numbers of those it is made of.
    pub shapes: Vec<(Vec<u64>, Vector)>,
    /// How many of the chosen shapes it changes nothing in.
    pub left: usize,
    /// How many points those it changes had, and would have.
    pub before: usize,
    pub after: usize,
    /// The most the new lines stray from the old ones.
    pub gap: f64,
}

impl Smoothing {
    /// The points by which the new shapes are edited.
    pub(in crate::ui::drawing) fn anchors(&self) -> Vec<P> {
        let mut out = Vec::new();
        for (_, v) in &self.shapes {
            v.each(&mut |m| {
                if let Prim::Bezier { anchors, .. } = &m.prim {
                    out.extend(anchors.iter().map(|a| a.at));
                }
            });
        }
        out
    }
}

impl App {
    /// Works the preview out again if the shapes or the settings changed.
    pub(super) fn refresh_smoothing(&mut self) {
        let how = (self.shape_windows.curve_fit.how(self.work.doc.job.units == Units::Mm), self.shape_windows.curve_fit.join);
        let same = self.shape_windows.curve_fit.preview.as_ref().is_some_and(|p| {
            p.how == how
                && p.of.len() == self.work.chosen_vectors().count()
                && p.of.iter().zip(self.work.chosen_vectors()).all(|(a, v)| a.0 == v.id && a.1 == v.paths)
        });
        if !same {
            let of = self.work.chosen_vectors().map(|v| (v.id, v.paths.clone())).collect();
            self.shape_windows.curve_fit.preview = Some(Preview { how, of, result: self.smoothing() });
        }
    }

    /// What smoothing the chosen shapes would make, as the window's settings are now.
    fn smoothing(&self) -> Smoothing {
        let how = self.shape_windows.curve_fit.how(self.work.doc.job.units == Units::Mm);
        let chosen: Vec<&Vector> = self.work.chosen_vectors().collect();
        let usable: Vec<&Vector> = chosen.iter().copied().filter(|v| !self.has_rules(v.id) && can_smooth(v)).collect();
        let mut out = Smoothing { left: chosen.len() - usable.len(), ..Smoothing::default() };
        let shapes = if self.shape_windows.curve_fit.join {
            joined_shapes(&usable, how.tol)
        } else {
            usable.iter().map(|v| (vec![v.id], (*v).clone())).collect()
        };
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
                    let before: usize = chosen.iter().filter(|v| from.contains(&v.id)).map(|v| points(v)).sum();
                    out.before += before;
                    out.after += points(&shape);
                    out.shapes.push((from, shape));
                }
                None => out.left += 1,
            }
        }
        out
    }

    /// Whether a drawing rule holds on to this shape.
    pub(in crate::ui::drawing) fn has_rules(&self, id: u64) -> bool {
        self.work.doc.constraints.iter().any(|c| c.items.iter().any(|e| e.vector() == id))
    }

    /// Puts the smoothed shapes in the place of the chosen ones, or beside them.
    pub(crate) fn apply_smoothing(&mut self) {
        self.refresh_smoothing();
        let Some(Preview { result, .. }) = self.shape_windows.curve_fit.preview.take() else { return };
        if result.shapes.is_empty() {
            return;
        }
        self.work.checkpoint();
        if self.shape_windows.curve_fit.replace {
            for (from, shape) in result.shapes {
                self.replace_shapes(&from, shape);
            }
        } else {
            self.work.selection.shapes = result
                .shapes
                .into_iter()
                .map(|(_, mut shape)| {
                    shape.each_mut(&mut |v| v.id = self.work.doc.new_id());
                    let id = shape.id;
                    self.work.doc.vectors.push(shape);
                    id
                })
                .collect();
        }
        self.work.selection.picked_nodes.clear();
        self.work.notices.status = tf!("Smoothed: {} points before, {} now.", result.before, result.after);
        self.note_changed_shapes();
    }

    /// Puts a shape in the place of those it is made of: it goes by the first one's number, so it
    /// stays in the toolpaths they are in.
    fn replace_shapes(&mut self, from: &[u64], shape: Vector) {
        let id = shape.id;
        let gone = |v: u64| from.contains(&v) && v != id;
        if let Some(v) = self.work.doc.vectors.iter_mut().find(|v| v.id == id) {
            *v = shape;
        }
        self.work.doc.vectors.retain(|v| !gone(v.id));
        self.work.selection.shapes.retain(|v| !gone(*v));
        for t in &mut self.work.doc.toolpaths {
            if t.op.source.iter().any(|v| gone(*v)) {
                let here = t.op.source.iter().position(|v| from.contains(v)).unwrap_or(0);
                t.op.source.retain(|v| !from.contains(v));
                t.op.source.insert(here.min(t.op.source.len()), id);
            }
        }
        // What they were drawn with no longer applies.
        for v in from {
            self.work.doc.shape_formulas.remove(v);
        }
        self.work.doc.fillets.retain(|m| !from.contains(&m.vector));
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
    v.dimension.is_none() && v.on_curve.is_none() && matches!(v.prim, Prim::Free | Prim::Bezier { .. } | Prim::Arc { .. })
}

/// The shape smoothed; none when that changes nothing.
fn smoothed(v: &Vector, how: FitHow) -> Option<Smoothed> {
    if v.is_group() {
        return group_smoothed(v, how);
    }
    if !can_smooth(v) || matches!(v.prim, Prim::Arc { .. }) {
        return None;
    }
    let fits: Vec<Fitted> = v.paths.iter().map(|p| fitted(p, how)).collect();
    let had = match &v.prim {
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
    Some(Smoothed { shape: Vector { paths, prim, ..v.clone() }, points, gap })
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
    let mut shape = Vector { members, ..v.clone() };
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
