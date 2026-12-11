//! Distort: bending shapes inside an envelope.
//!
//! A component can be distorted the same way (Model > Distort Selected Component opens this
//! form): with one component selected and, for an envelope on curves, the curves as the only
//! vectors, its heights follow the envelope, in one step to undo ("Envelope Distort Component").

use crate::geom::{self, Path, P};
use crate::project::shapes::Envelope;
use crate::project::Prim;
use crate::ui::app::*;
use crate::ui::drawing::turnedbox::box_turned;
use crate::ui::drawing::types::EnvelopeKind;

#[cfg(test)]
mod tests;

/// The Distort Selected Component command.
pub(crate) const DISTORT_COMPONENT_COMMAND: u32 = 33265;

impl App {
    /// Which shapes are distorted and which are the curves, in the order they were clicked.
    fn envelope_parts(&self, kind: EnvelopeKind) -> Result<(Vec<u64>, Vec<u64>), String> {
        let order: Vec<u64> =
            self.work.selection.shapes.iter().copied().filter(|id| self.work.doc.vectors.iter().any(|v| v.id == *id)).collect();
        let curves_wanted = match kind {
            EnvelopeKind::BoundingBox => 0,
            EnvelopeKind::OneCurve => 1,
            EnvelopeKind::TwoCurves => 2,
        };
        // A selected component with only the curves chosen: the component is what bends.
        let component = self.work.selection.component.filter(|i| *i < self.work.doc.components.len());
        if order.len() == curves_wanted && component.is_some() {
            for id in &order {
                let Some(v) = self.work.doc.vectors.iter().find(|v| v.id == *id) else { continue };
                if v.paths.len() != 1 || v.paths[0].closed || v.paths[0].pts.len() < 2 {
                    return Err(crate::i18n::tr("The last selected shapes must be open lines.").to_string());
                }
            }
            if component.is_some_and(|i| !self.work.doc.components[i].visible) {
                return Err(crate::i18n::tr(
                    "The selected component is not visible. To work with a selected component it must be visible.",
                )
                .to_string());
            }
            return Ok((Vec::new(), order));
        }
        if order.len() <= curves_wanted {
            return Err(match curves_wanted {
                0 => crate::i18n::tr("Select the object to distort.").to_string(),
                1 => crate::i18n::tr("Select the object, then one open line under it.").to_string(),
                _ => crate::i18n::tr("Select the object, then two open lines.").to_string(),
            });
        }
        let (objects, curves) = order.split_at(order.len() - curves_wanted);
        for id in curves {
            let Some(v) = self.work.doc.vectors.iter().find(|v| v.id == *id) else { continue };
            if v.paths.len() != 1 || v.paths[0].closed || v.paths[0].pts.len() < 2 {
                return Err(crate::i18n::tr("The last selected shapes must be open lines.").to_string());
            }
        }
        Ok((objects.to_vec(), curves.to_vec()))
    }

    /// Says whether the selection suits the chosen envelope.
    pub(crate) fn envelope_check(&self, kind: EnvelopeKind) -> Result<(), String> {
        self.envelope_parts(kind).map(|_| ())
    }

    /// Puts the selection into an envelope.
    pub(crate) fn apply_envelope(&mut self, kind: EnvelopeKind) -> bool {
        let (objects, curves) = match self.envelope_parts(kind) {
            Ok(parts) => parts,
            Err(why) => {
                self.work.notices.status = why;
                return false;
            }
        };
        let component = if objects.is_empty() { self.work.selection.component.map(|i| (i, self.component_grid(i))) } else { None };
        let bounds = match &component {
            Some((_, g)) => raised_bounds(g),
            None => geom::bbox(self.work.doc.vectors.iter().filter(|v| objects.contains(&v.id)).flat_map(|v| v.paths.iter())),
        };
        let Some((lo, hi)) = bounds else { return false };
        let curve_routes = self.envelope_curves(&curves, lo, hi);
        let step = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(geom::NEAR) / 48.0;
        let orig: Vec<(u64, Vec<Path>)> = self
            .work
            .doc
            .vectors
            .iter()
            .filter(|v| objects.contains(&v.id))
            .map(|v| (v.id, v.paths.iter().map(|p| densify(p, step)).collect()))
            .collect();
        // Round turned shapes, their own box.
        let straight = crate::project::TurnedBox { angle: 0.0, lo, hi };
        let own = matches!(&self.drawing.left, LeftForm::Xform(f) if f.own_box) && kind == EnvelopeKind::BoundingBox && component.is_none();
        let round = box_turned(&self.work).filter(|_| own).unwrap_or(straight);
        let (lo, hi, corners) = (round.lo, round.hi, round.corners());
        let envelope = Envelope { orig, lo, hi, corners, curves: curve_routes, angle: round.angle, component };
        self.drawing.envelope = Some(envelope.clone());
        self.drawing.rules.keep(&mut self.work, |work| {
            work.checkpoint();
            bend_shapes(work, &envelope);
        });
        self.bend_component(&envelope);
        self.work.selection.shapes = objects;
        self.work.notices.status = crate::i18n::tr("Distortion applied.").into();
        true
    }

    /// The bottom and top lines of an envelope on curves: one curve chosen is the bottom, with the
    /// top as far above it as the box from `lo` to `hi` is tall; of two, the lower is the bottom.
    fn envelope_curves(&self, curves: &[u64], lo: P, hi: P) -> Option<(Vec<P>, Vec<P>)> {
        // Both curves were checked to be one open line each when the selection was sorted out.
        let route = |app: &App, id: u64| {
            app.work.doc.vectors.iter().find(|v| v.id == id).and_then(|v| v.paths.first()).map_or_else(Vec::new, route_of)
        };
        match curves {
            [c] => {
                let bottom = route(self, *c);
                let up = hi[1] - lo[1];
                let top: Vec<P> = bottom.iter().map(|p| [p[0], p[1] + up]).collect();
                Some((bottom, top))
            }
            [a, b] => {
                let (mut first, mut second) = (route(self, *a), route(self, *b));
                let mean = |r: &[P]| r.iter().map(|p| p[1]).sum::<f64>() / r.len() as f64;
                if mean(&first) > mean(&second) {
                    std::mem::swap(&mut first, &mut second);
                }
                // Both run the same way, left to right, whichever way they were drawn.
                for r in [&mut first, &mut second] {
                    if r[0][0] > r[r.len() - 1][0] {
                        r.reverse();
                    }
                }
                Some((first, second))
            }
            _ => None,
        }
    }

    /// Bends the component being distorted, when there is one.
    fn bend_component(&mut self, env: &Envelope) {
        let Some((i, before)) = &env.component else { return };
        let warped = env.warp(before);
        if *i < self.work.doc.components.len() && crate::ui::model::modeltools::surface_from(&warped).is_some() {
            self.replace_heights(*i, &warped);
            self.work.selection.component = Some(*i);
        }
    }

    /// Moves one corner of the envelope.
    pub(crate) fn move_envelope_corner(&mut self, corner: usize, to: P) {
        if let Some(env) = &mut self.drawing.envelope {
            env.corners[corner] = to;
        }
        let Some(env) = self.drawing.envelope.clone() else { return };
        self.bend_component(&env);
        bend_shapes(&mut self.work, &env);
    }

    /// The handles only exist while the Distort form is open.
    pub(crate) fn drop_stale_envelope(&mut self) {
        if self.drawing.envelope.is_some() && !matches!(&self.drawing.left, LeftForm::Xform(f) if f.kind == Xform::Distort) {
            self.drawing.envelope = None;
        }
    }

    /// Finishes: the shapes keep their new form and the handles go away.
    pub(crate) fn bake_envelope(&mut self) {
        self.drawing.envelope = None;
    }
}

/// Reshapes the shapes from their originals and the envelope as it is now.
fn bend_shapes(work: &mut Work, env: &Envelope) {
    for (id, paths) in &env.orig {
        if let Some(v) = work.doc.vectors.iter_mut().find(|v| v.id == *id) {
            v.paths = paths.iter().map(|p| Path { pts: p.pts.iter().map(|q| env.map(*q)).collect(), closed: p.closed }).collect();
            v.prim = Prim::Free;
        }
    }
}

/// The box around the raised cells of a component's heights.
fn raised_bounds(g: &crate::model3d::relief::Grid) -> Option<(P, P)> {
    let mut b: Option<(P, P)> = None;
    for iy in 0..g.ny {
        for ix in 0..g.nx {
            if g.data[iy * g.nx + ix] > 0.0 {
                let p = [ix as f64 * g.cell, iy as f64 * g.cell];
                b = Some(b.map_or((p, p), |(l, h)| ([l[0].min(p[0]), l[1].min(p[1])], [h[0].max(p[0]), h[1].max(p[1])])));
            }
        }
    }
    b
}

fn route_of(path: &Path) -> Vec<P> {
    let mut r = path.pts.clone();
    if path.closed {
        r.push(r[0]);
    }
    r
}

/// Adds points along long straight stretches, so they can bend.
fn densify(path: &Path, step: f64) -> Path {
    let mut pts = Vec::with_capacity(path.pts.len());
    for (a, b) in path.segments() {
        pts.push(a);
        let n = ((a[0] - b[0]).hypot(a[1] - b[1]) / step).ceil() as usize;
        for i in 1..n {
            let t = i as f64 / n as f64;
            pts.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }
    if !path.closed {
        pts.extend(path.pts.last());
    }
    Path { pts, closed: path.closed }
}
