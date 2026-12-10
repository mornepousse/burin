//! Distort: bending shapes inside an envelope.
//!
//! A component can be distorted the same way (Model > Distort Selected Component opens this
//! form): with one component selected and, for an envelope on curves, the curves as the only
//! vectors, its heights follow the envelope, in one step to undo ("Envelope Distort Component").

use crate::geom::{self, Path, P};
use crate::ui::app::*;

/// The Distort Selected Component command.
pub const DISTORT_COMPONENT_COMMAND: u32 = 33265;

/// How many divisions each way the lattice a component is bent through has.
pub const LATTICE: usize = 100;

/// How the envelope around the shapes is defined.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EnvelopeKind {
    BoundingBox,
    OneCurve,
    TwoCurves,
}

/// A distortion in progress: the shapes as they were and the box they came from.
#[derive(Clone, Debug)]
pub struct Envelope {
    orig: Vec<(u64, Vec<Path>)>,
    lo: P,
    hi: P,
    /// Bottom left, bottom right, top right, top left.
    pub corners: [P; 4],
    curves: Option<(Vec<P>, Vec<P>)>,
    /// How far the box is turned, in degrees.
    angle: f64,
    /// A component being distorted, and its heights before.
    component: Option<(usize, crate::model3d::relief::Grid)>,
}

impl Envelope {
    fn map(&self, p: P) -> P {
        let p = crate::ui::drawing::turnedbox::spun(p, -self.angle);
        let (w, h) = ((self.hi[0] - self.lo[0]).max(crate::geom::SAME), (self.hi[1] - self.lo[1]).max(crate::geom::SAME));
        let (u, v) = ((p[0] - self.lo[0]) / w, (p[1] - self.lo[1]) / h);
        let (bottom, top) = match &self.curves {
            Some((b, t)) => (at_fraction(b, u), at_fraction(t, u)),
            None => {
                let [a, b, c, d] = self.corners;
                ([a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u], [d[0] + (c[0] - d[0]) * u, d[1] + (c[1] - d[1]) * u])
            }
        };
        [bottom[0] + (top[0] - bottom[0]) * v, bottom[1] + (top[1] - bottom[1]) * v]
    }

    pub fn has_handles(&self) -> bool {
        self.curves.is_none()
    }

    /// Where the bottom and top edges are at a fraction across.
    fn edges(&self, u: f64) -> (P, P) {
        match &self.curves {
            Some((b, t)) => (at_fraction(b, u), at_fraction(t, u)),
            None => {
                let [a, b, c, d] = self.corners;
                ([a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u], [d[0] + (c[0] - d[0]) * u, d[1] + (c[1] - d[1]) * u])
            }
        }
    }

    /// A component's heights carried into the envelope: each cell spread to where the envelope puts it, finely
    /// enough that a stretched envelope leaves no gaps.
    fn warp(&self, src: &crate::model3d::relief::Grid) -> crate::model3d::relief::Grid {
        let (nx, ny, cell) = (src.nx, src.ny, src.cell);
        let (w, h) = ((self.hi[0] - self.lo[0]).max(crate::geom::SAME), (self.hi[1] - self.lo[1]).max(crate::geom::SAME));
        let mut out = crate::model3d::relief::Grid { data: vec![0.0; nx * ny], ..src.clone() };
        // How much the envelope stretches the box, for how many samples a cell takes.
        let mut reach = [0.0f64; 2];
        for (i, j) in [(0, 1), (3, 2)] {
            reach[0] = reach[0].max((self.corners[j][0] - self.corners[i][0]).hypot(self.corners[j][1] - self.corners[i][1]) / w);
        }
        for (i, j) in [(0, 3), (1, 2)] {
            reach[1] = reach[1].max((self.corners[j][0] - self.corners[i][0]).hypot(self.corners[j][1] - self.corners[i][1]) / h);
        }
        let stretch = match &self.curves {
            Some((b, t)) => {
                let length = |r: &[P]| r.windows(2).map(|q| (q[1][0] - q[0][0]).hypot(q[1][1] - q[0][1])).sum::<f64>();
                let tall = b.iter().zip(t.iter()).map(|(p, q)| (q[1] - p[1]).abs()).fold(h, f64::max);
                (length(b).max(length(t)) / w).max(tall / h)
            }
            None => reach[0].max(reach[1]),
        };
        let k = ((2.0 * stretch).ceil() as usize).clamp(2, 8);
        let (ix0, ix1) = (((self.lo[0] / cell).floor().max(0.0)) as usize, (((self.hi[0] / cell).ceil() as usize) + 1).min(nx));
        let (iy0, iy1) = (((self.lo[1] / cell).floor().max(0.0)) as usize, (((self.hi[1] / cell).ceil() as usize) + 1).min(ny));
        // A component is bent through a lattice of 100 by 100 over its box:
        // the envelope is worked out at its points, and each place between them is blended.
        let n = LATTICE;
        let lattice: Vec<P> = (0..=n)
            .flat_map(|j| (0..=n).map(move |i| (i, j)))
            .map(|(i, j)| {
                let (bottom, top) = self.edges(i as f64 / n as f64);
                let v = j as f64 / n as f64;
                [bottom[0] + (top[0] - bottom[0]) * v, bottom[1] + (top[1] - bottom[1]) * v]
            })
            .collect();
        let place = |u: f64, v: f64| -> P {
            let (fu, fv) = (u.clamp(0.0, 1.0) * n as f64, v.clamp(0.0, 1.0) * n as f64);
            let (i, j) = ((fu as usize).min(n - 1), (fv as usize).min(n - 1));
            let (s, t) = (fu - i as f64, fv - j as f64);
            let at = |i: usize, j: usize| lattice[j * (n + 1) + i];
            let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
            let lower = [a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s];
            let upper = [d[0] + (c[0] - d[0]) * s, d[1] + (c[1] - d[1]) * s];
            [lower[0] + (upper[0] - lower[0]) * t, lower[1] + (upper[1] - lower[1]) * t]
        };
        for iy in iy0..iy1 {
            for ix in ix0..ix1 {
                let height = src.data[iy * nx + ix];
                if height <= 0.0 {
                    continue;
                }
                for sy in 0..k {
                    let y = iy as f64 * cell - cell / 2.0 + (sy as f64 + 0.5) / k as f64 * cell;
                    let v = (y - self.lo[1]) / h;
                    for sx in 0..k {
                        let x = ix as f64 * cell - cell / 2.0 + (sx as f64 + 0.5) / k as f64 * cell;
                        let p = place((x - self.lo[0]) / w, v);
                        let (qx, qy) = ((p[0] / cell).round(), (p[1] / cell).round());
                        if qx >= 0.0 && qy >= 0.0 && (qx as usize) < nx && (qy as usize) < ny {
                            let d = &mut out.data[qy as usize * nx + qx as usize];
                            *d = d.max(height);
                        }
                    }
                }
            }
        }
        out
    }
}

impl App {
    /// Which shapes are distorted and which are the curves, in the order they were clicked.
    fn envelope_parts(&self, kind: EnvelopeKind) -> Result<(Vec<u64>, Vec<u64>), String> {
        let order: Vec<u64> = self.selected.iter().copied().filter(|id| self.doc.vectors.iter().any(|v| v.id == *id)).collect();
        let curves_wanted = match kind {
            EnvelopeKind::BoundingBox => 0,
            EnvelopeKind::OneCurve => 1,
            EnvelopeKind::TwoCurves => 2,
        };
        // A selected component with only the curves chosen: the component is what bends.
        let component = self.selected_comp.filter(|i| *i < self.doc.components.len());
        if order.len() == curves_wanted && component.is_some() {
            for id in &order {
                let Some(v) = self.doc.vectors.iter().find(|v| v.id == *id) else { continue };
                if v.paths.len() != 1 || v.paths[0].closed || v.paths[0].pts.len() < 2 {
                    return Err(crate::i18n::tr("The last selected shapes must be open lines.").to_string());
                }
            }
            if component.is_some_and(|i| !self.doc.components[i].visible) {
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
            let Some(v) = self.doc.vectors.iter().find(|v| v.id == *id) else { continue };
            if v.paths.len() != 1 || v.paths[0].closed || v.paths[0].pts.len() < 2 {
                return Err(crate::i18n::tr("The last selected shapes must be open lines.").to_string());
            }
        }
        Ok((objects.to_vec(), curves.to_vec()))
    }

    /// Says whether the selection suits the chosen envelope.
    pub fn envelope_check(&self, kind: EnvelopeKind) -> Result<(), String> {
        self.envelope_parts(kind).map(|_| ())
    }

    /// Puts the selection into an envelope.
    pub fn apply_envelope(&mut self, kind: EnvelopeKind) -> bool {
        let (objects, curves) = match self.envelope_parts(kind) {
            Ok(parts) => parts,
            Err(why) => {
                self.status = why;
                return false;
            }
        };
        let component = if objects.is_empty() { self.selected_comp.map(|i| (i, self.component_grid(i))) } else { None };
        let bounds = match &component {
            Some((_, g)) => {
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
            None => geom::bbox(self.doc.vectors.iter().filter(|v| objects.contains(&v.id)).flat_map(|v| v.paths.iter())),
        };
        let Some((lo, hi)) = bounds else { return false };
        // Both curves were checked to be one open line each when the selection was sorted out.
        let route =
            |app: &App, id: u64| app.doc.vectors.iter().find(|v| v.id == id).and_then(|v| v.paths.first()).map_or_else(Vec::new, route_of);
        let curve_routes = match curves.as_slice() {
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
        };
        let step = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(crate::geom::NEAR) / 48.0;
        let orig: Vec<(u64, Vec<Path>)> = self
            .doc
            .vectors
            .iter()
            .filter(|v| objects.contains(&v.id))
            .map(|v| (v.id, v.paths.iter().map(|p| densify(p, step)).collect()))
            .collect();
        // Round turned shapes, their own box.
        let straight = crate::ui::drawing::turnedbox::TurnedBox { angle: 0.0, lo, hi };
        let own = matches!(&self.left, LeftForm::Xform(f) if f.own_box) && kind == EnvelopeKind::BoundingBox && component.is_none();
        let round = self.box_turned().filter(|_| own).unwrap_or(straight);
        let (lo, hi, corners) = (round.lo, round.hi, round.corners());
        let envelope = Envelope { orig, lo, hi, corners, curves: curve_routes, angle: round.angle, component };
        self.keep_rules(|a| {
            a.checkpoint();
            a.envelope = Some(envelope);
            a.redraw_envelope();
        });
        self.selected = objects;
        self.status = crate::i18n::tr("Distortion applied.").into();
        true
    }

    /// Reshapes the shapes from their originals and the envelope as it is now.
    fn redraw_envelope(&mut self) {
        let Some(env) = self.envelope.clone() else { return };
        if let Some((i, before)) = &env.component {
            let warped = env.warp(before);
            if *i < self.doc.components.len() && crate::ui::model::modeltools::surface_from(&warped).is_some() {
                self.replace_heights(*i, &warped);
                self.selected_comp = Some(*i);
            }
        }
        for (id, paths) in &env.orig {
            if let Some(v) = self.doc.vectors.iter_mut().find(|v| v.id == *id) {
                v.paths = paths.iter().map(|p| Path { pts: p.pts.iter().map(|q| env.map(*q)).collect(), closed: p.closed }).collect();
                v.prim = Prim::Free;
            }
        }
    }

    /// Moves one corner of the envelope.
    pub fn move_envelope_corner(&mut self, corner: usize, to: P) {
        if let Some(env) = &mut self.envelope {
            env.corners[corner] = to;
        }
        self.redraw_envelope();
    }

    /// The handles only exist while the Distort form is open.
    pub fn drop_stale_envelope(&mut self) {
        if self.envelope.is_some() && !matches!(&self.left, LeftForm::Xform(f) if f.kind == Xform::Distort) {
            self.envelope = None;
        }
    }

    /// Finishes: the shapes keep their new form and the handles go away.
    pub fn bake_envelope(&mut self) {
        self.envelope = None;
    }
}

fn route_of(path: &Path) -> Vec<P> {
    let mut r = path.pts.clone();
    if path.closed {
        r.push(r[0]);
    }
    r
}

/// The point a fraction of the way along a polyline.
fn at_fraction(route: &[P], t: f64) -> P {
    let total: f64 = route.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum();
    let mut left = t.clamp(0.0, 1.0) * total;
    for w in route.windows(2) {
        let d = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        if left <= d && d > 0.0 {
            let k = left / d;
            return [w[0][0] + (w[1][0] - w[0][0]) * k, w[0][1] + (w[1][1] - w[0][1]) * k];
        }
        left -= d;
    }
    *route.last().unwrap_or(&[0.0, 0.0])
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{bbox, rect};
    use crate::ui::ui_tests::new_job as app;

    fn square(a: &mut App) -> u64 {
        a.doc.add_vector(vec![Path::closed(rect([5.0, 5.0], 4.0, 4.0, 0.0))], Prim::Free)
    }

    #[test]
    fn a_new_envelope_leaves_the_shape_where_it_was() {
        let mut a = app();
        let s = square(&mut a);
        a.selected = vec![s];
        assert!(a.apply_envelope(EnvelopeKind::BoundingBox));
        let (lo, hi) = bbox(&a.doc.vectors[0].paths).unwrap();
        assert!((lo[0] - 3.0).abs() < 1e-9 && (hi[1] - 7.0).abs() < 1e-9, "{lo:?} {hi:?}");
        assert!(a.doc.vectors[0].paths[0].pts.len() > 4, "points were added so sides can bend");
    }

    #[test]
    fn moving_a_corner_makes_a_keystone_and_undo_restores_it() {
        let mut a = app();
        let s = square(&mut a);
        a.selected = vec![s];
        a.apply_envelope(EnvelopeKind::BoundingBox);
        a.move_envelope_corner(2, [9.0, 9.0]);
        let v = &a.doc.vectors[0];
        assert!(v.paths[0].pts.iter().any(|p| (p[0] - 9.0).abs() < 1e-6 && (p[1] - 9.0).abs() < 1e-6), "the corner went there");
        assert!(v.paths[0].pts.iter().any(|p| (p[0] - 3.0).abs() < 1e-6 && (p[1] - 3.0).abs() < 1e-6), "the opposite one stayed");
        let on_top = at_fraction(&[[3.0, 7.0], [9.0, 9.0]], 0.5);
        assert!(v.paths[0].pts.iter().any(|p| (p[0] - on_top[0]).abs() < 0.2 && (p[1] - on_top[1]).abs() < 0.1), "the top side leans");
        a.bake_envelope();
        assert!(a.envelope.is_none());
        a.do_undo();
        assert_eq!(a.doc.vectors[0].paths[0].pts.len(), 4, "one undo brings the original back");
    }

    #[test]
    fn a_shape_above_one_curve_follows_it() {
        let mut a = app();
        let s = a.doc.add_vector(vec![Path::closed(rect([5.0, 6.0], 6.0, 2.0, 0.0))], Prim::Free);
        let curve = a.doc.add_vector(vec![Path::open(vec![[1.0, 1.0], [5.0, 3.0], [9.0, 1.0]])], Prim::Free);
        a.selected = vec![s, curve];
        assert!(a.envelope_check(EnvelopeKind::OneCurve).is_ok());
        assert!(a.apply_envelope(EnvelopeKind::OneCurve));
        let pts = &a.doc.vectors[0].paths[0].pts;
        let low = pts.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
        assert!((low - 1.0).abs() < 1e-6, "its bottom sits on the curve: {low}");
        let peak = pts.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
        assert!((peak - 5.0).abs() < 0.1, "the top is the height above the curve's middle: {peak}");
        assert_eq!(a.selected, vec![s]);
        assert!(!a.envelope.as_ref().unwrap().has_handles());
    }

    #[test]
    fn a_shape_between_two_curves_fills_the_space_whichever_way_they_were_drawn() {
        let mut a = app();
        let s = square(&mut a);
        let top = a.doc.add_vector(vec![Path::open(vec![[9.0, 9.0], [1.0, 9.0]])], Prim::Free);
        let bottom = a.doc.add_vector(vec![Path::open(vec![[1.0, 1.0], [9.0, 1.0]])], Prim::Free);
        a.selected = vec![s, top, bottom];
        assert!(a.apply_envelope(EnvelopeKind::TwoCurves));
        let (lo, hi) = bbox(&a.doc.vectors[0].paths).unwrap();
        for (got, want) in [(lo[0], 1.0), (lo[1], 1.0), (hi[0], 9.0), (hi[1], 9.0)] {
            assert!((got - want).abs() < 1e-6, "{lo:?} {hi:?}");
        }
        // Not twisted: the square's first corner is still bottom left.
        assert!((a.doc.vectors[0].paths[0].pts[0][0] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn undo_while_distorting_removes_the_handles_too() {
        let mut a = app();
        let s = square(&mut a);
        a.selected = vec![s];
        a.apply_envelope(EnvelopeKind::BoundingBox);
        a.do_undo();
        assert!(a.envelope.is_none(), "dragging a stale corner would redo the distortion");
        assert_eq!(a.doc.vectors[0].paths[0].pts.len(), 4);
    }

    #[test]
    fn leaving_the_form_any_other_way_keeps_the_new_form_and_drops_the_handles() {
        let mut a = app();
        let s = square(&mut a);
        a.selected = vec![s];
        a.start_xform(Xform::Distort);
        a.apply_envelope(EnvelopeKind::BoundingBox);
        a.move_envelope_corner(2, [9.0, 9.0]);
        a.drop_stale_envelope();
        assert!(a.envelope.is_some(), "still in the form");
        a.left = LeftForm::None;
        a.drop_stale_envelope();
        assert!(a.envelope.is_none());
        assert!(bbox(&a.doc.vectors[0].paths).unwrap().1[0] > 8.9);
    }

    #[test]
    fn the_wrong_selection_is_explained() {
        let mut a = app();
        assert!(a.envelope_check(EnvelopeKind::BoundingBox).unwrap_err().contains("Select the object"));
        assert!(!a.apply_envelope(EnvelopeKind::BoundingBox));
        let s = square(&mut a);
        let t = square(&mut a);
        a.selected = vec![s];
        assert!(a.envelope_check(EnvelopeKind::OneCurve).unwrap_err().contains("one open line"));
        a.selected = vec![s, t];
        assert!(a.envelope_check(EnvelopeKind::OneCurve).unwrap_err().contains("open lines"), "a closed shape can't be the curve");
    }
}
