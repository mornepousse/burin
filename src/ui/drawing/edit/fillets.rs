//! Rounding a corner under a click: finding the corner, working out the fillet, showing it beforehand.

use crate::geom::{self, corner_points, round_corner, FilletKind, P};
use crate::project::constraints::hold_fillet;
use crate::project::Prim;
use crate::ui::app::*;

/// A fillet worked out: the path's new points, the arc alone, and where it starts and ends.
struct FilletPlan {
    vi: usize,
    pi: usize,
    pts: Vec<P>,
    arc: Vec<P>,
    start: P,
    end: P,
}

impl App {
    /// Rounds the sharp corner nearest to `at`, within `reach`.
    pub(crate) fn fillet_at(&mut self, at: P, reach: f64, radius: f64, kind: FilletKind) -> bool {
        let done = self.keep_rules(|a| a.fillet_inner(at, reach, radius, kind));
        if let Some((id, start, end)) = self.rules.new_fillet.take() {
            hold_fillet(&mut self.doc, id, start, end);
        }
        done
    }

    fn fillet_inner(&mut self, at: P, reach: f64, radius: f64, kind: FilletKind) -> bool {
        let plan = match self.fillet_plan(at, reach, radius, kind) {
            Ok(plan) => plan,
            Err(why) => {
                self.status = why.into();
                return false;
            }
        };
        self.checkpoint();
        if kind == FilletKind::Normal {
            self.rules.new_fillet = Some((self.doc.vectors[plan.vi].id, plan.start, plan.end));
        }
        // What the corner was, kept so a click on it later can put it back or change the fillet.
        let id = self.doc.vectors[plan.vi].id;
        let old = self.doc.vectors[plan.vi].paths[plan.pi].pts.clone();
        if let Some(mark) = crate::project::FilletMark::between(id, plan.pi, &old, &plan.pts, kind, radius) {
            self.doc.fillets.push(mark);
        }
        let v = &mut self.doc.vectors[plan.vi];
        v.paths[plan.pi].pts = plan.pts;
        v.prim = Prim::Free;
        true
    }

    /// The corner a click at `at` takes: the nearest real corner (a turn of more than a few degrees)
    /// within reach, else the nearest point. Shapes drawn as many short pieces (curves) have points
    /// all along them, which aren't corners.
    fn fillet_corner(&self, at: P, reach: f64) -> Option<(usize, usize, usize)> {
        let mut sharp: Option<(f64, usize, usize, usize)> = None;
        let mut any: Option<(f64, usize, usize, usize)> = None;
        for (vi, v) in self.doc.vectors.iter().enumerate() {
            if !self.doc.can_pick(v) {
                continue;
            }
            for (pi, path) in v.paths.iter().enumerate() {
                let n = path.pts.len();
                for (i, q) in path.pts.iter().enumerate() {
                    let d = (q[0] - at[0]).hypot(q[1] - at[1]);
                    if d > reach * 1.6 {
                        continue;
                    }
                    if d <= reach && any.is_none_or(|b| d < b.0) {
                        any = Some((d, vi, pi, i));
                    }
                    if n < 3 || !path.closed && (i == 0 || i == n - 1) {
                        continue;
                    }
                    let (a, b) = (path.pts[(i + n - 1) % n], path.pts[(i + 1) % n]);
                    let (u, w) = ([q[0] - a[0], q[1] - a[1]], [b[0] - q[0], b[1] - q[1]]);
                    let turn = (u[0] * w[1] - u[1] * w[0]).atan2(u[0] * w[0] + u[1] * w[1]).abs();
                    if turn > 12f64.to_radians() && sharp.is_none_or(|b| d < b.0) {
                        sharp = Some((d, vi, pi, i));
                    }
                }
            }
        }
        sharp.or(any).map(|(_, vi, pi, i)| (vi, pi, i))
    }

    /// The corner under `at` and the rounded corner a click would make there, to show beforehand.
    pub(crate) fn fillet_preview(&self, at: P, reach: f64, radius: f64, kind: FilletKind) -> Option<(P, Option<Vec<P>>)> {
        // A corner rounded before: what a click gives back (the corner as it was).
        if let Some(m) = self.doc.fillet_mark_at(at, reach) {
            return self.doc.fillet_mark_preview(m, at);
        }
        let (vi, pi, i) = self.fillet_corner(at, reach)?;
        let corner = self.doc.vectors[vi].paths[pi].pts[i];
        let arc = self.fillet_plan(at, reach, radius, kind).ok().map(|p| p.arc);
        Some((corner, arc))
    }

    /// Works out a fillet at the corner under `at`: the shape's new points.
    fn fillet_plan(&self, at: P, reach: f64, radius: f64, kind: FilletKind) -> Result<FilletPlan, &'static str> {
        let Some((vi, pi, i)) = self.fillet_corner(at, reach) else {
            return Err(crate::i18n::tr("Click on a corner of a shape."));
        };
        let path = &self.doc.vectors[vi].paths[pi];
        let n = path.pts.len();
        if !path.closed && (i == 0 || i == n - 1) || n < 3 {
            return Err(crate::i18n::tr("That point is the end of a line, not a corner."));
        }
        // A rounded corner between curves too: where the two sides, moved in by the radius, meet
        // is the arc's centre, and the arc touches each side at the foot from there.
        if kind == FilletKind::Normal {
            if let Some(plan) = round_corner(&path.pts, path.closed, i, radius) {
                // A rounded corner's arc always has its two ends.
                return Ok(FilletPlan { vi, pi, start: plan.1[0], end: *plan.1.last().unwrap(), arc: plan.1, pts: plan.0 });
            }
        }
        let (a, c, b) = (path.pts[(i + n - 1) % n], path.pts[i], path.pts[(i + 1) % n]);
        // A T-bone goes along the side the click is nearer to: clicking a little on one side of the
        // corner or the other chooses.
        let t_on_first = geom::dist2_seg(at, c, a) < geom::dist2_seg(at, c, b);
        let Some(replacement) = corner_points(a, c, b, radius, kind, t_on_first) else {
            return Err(crate::i18n::tr("That corner is too small or too flat for this radius."));
        };
        let mut pts = path.pts.clone();
        // Every replacement made above has points.
        let (start, end) = (replacement[0], *replacement.last().unwrap());
        pts.splice(i..=i, replacement.clone());
        Ok(FilletPlan { vi, pi, pts, arc: replacement, start, end })
    }
}
