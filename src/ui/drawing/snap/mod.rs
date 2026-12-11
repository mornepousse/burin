//! Smart snapping: the pointer catches on what is already drawn, and on guide lines.

use crate::geom::{self, P};
use crate::project::{Doc, Vector};
use crate::ui::app::Work;
use crate::ui::drawing::canvas::View2dState;
use crate::ui::drawing::types::Drag;
use crate::ui::model::viewprefs::ShownState;
use points::{crossing, nearest_on, shape_points};

mod guide_lines;
mod paint;
mod points;
mod snap_kind;
#[cfg(test)]
mod tests;

pub(super) use guide_lines::paint_guides;
pub(super) use paint::paint_snap;
pub(crate) use snap_kind::SnapKind;

/// A line's direction is held at multiples of this many degrees...
const LINE_ANGLE_STEP: f64 = 15.0;

/// ...when within this many degrees of one.
const LINE_ANGLE_CATCH: f64 = 3.0;

/// What the pointer caught on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SnapHit {
    pub at: P,
    pub kind: SnapKind,
    /// The points it lines up with, across and up.
    along: [Option<P>; 2],
}

impl View2dState {
    /// Shapes being moved or reshaped can't catch on themselves.
    fn snap_skips(&self, work: &Work) -> Vec<u64> {
        match &self.drag {
            Drag::Move { .. } => work.moving_ids(),
            Drag::Scale { .. } | Drag::Rotate { .. } | Drag::RotateCentre => work.selection.shapes.clone(),
            Drag::Node { id, .. } => vec![*id],
            Drag::Dimension(pull) => vec![pull.id],
            Drag::Sketch { elem, .. } => vec![elem.vector()],
            _ => Vec::new(),
        }
    }

    /// What the pointer at `w` catches on, nearest kind first.
    pub(crate) fn smart_snap(&self, work: &Work, shown: &ShownState, w: P) -> Option<SnapHit> {
        self.smart_snap_within(work, shown, w, 8.0)
    }

    /// The same, catching within `reach_px` pixels (lines and line-ups a little closer).
    pub(super) fn smart_snap_within(&self, work: &Work, shown: &ShownState, w: P, reach_px: f64) -> Option<SnapHit> {
        if self.snap_held_off {
            return None;
        }
        let px = 1.0 / self.scale as f64;
        let (reach, tight) = (reach_px * px, reach_px * 0.625 * px);
        let (guide, slant) = self.guides_near(&work.doc, shown, w, tight);
        if !self.snap_shapes {
            return guides_alone(w, guide, slant);
        }
        let skips = self.snap_skips(work);
        let long_enough = 16.0 * px;
        let keys = snap_keys(&work.doc, &skips, long_enough);
        let gap = |p: P| (p[0] - w[0]).hypot(p[1] - w[1]);
        if let Some(hit) = nearest_key(&keys, w, &[SnapKind::Point, SnapKind::Center], reach) {
            return Some(hit);
        }
        // Sides close to the pointer, for crossings and for catching on the shape itself.
        let near = sides_near(&work.doc, &skips, w, reach);
        if let Some(at) = nearest_crossing(&near, w, reach) {
            return Some(SnapHit { at, kind: SnapKind::Crossing, along: [None, None] });
        }
        if let Some(hit) = nearest_key(&keys, w, &[SnapKind::Middle], reach) {
            return Some(hit);
        }
        if let [Some(x), Some(y)] = guide {
            return Some(SnapHit { at: [x, y], kind: SnapKind::Guide, along: [None, None] });
        }
        if let Some(on) = near
            .iter()
            .filter(|s| geom::dist2_seg(w, s.0, s.1) < tight * tight)
            .map(|s| nearest_on(w, s.0, s.1))
            .min_by(|a, b| gap(*a).total_cmp(&gap(*b)))
        {
            return Some(SnapHit { at: on, kind: SnapKind::Edge, along: [None, None] });
        }
        if let (Some(at), [None, None]) = (slant, guide) {
            return Some(SnapHit { at, kind: SnapKind::Guide, along: [None, None] });
        }
        lined_up(&keys, w, tight, guide)
    }

    /// The guides the pointer at `w` is within `tight` of: the straight ones' places, across and
    /// up, and the nearest point on a guide turned at an angle.
    fn guides_near(&self, doc: &Doc, shown: &ShownState, w: P, tight: f64) -> ([Option<f64>; 2], Option<P>) {
        let mut guide: [Option<f64>; 2] = [None, None];
        // A guide turned at an angle catches on the nearest point along it.
        let mut slant: Option<P> = None;
        if shown.guides {
            // The guide being dragged doesn't catch on itself.
            let dragged = if let Drag::Guide(i) = self.drag { Some(i) } else { None };
            for (_, g) in doc.guides.iter().enumerate().filter(|(i, _)| Some(*i) != dragged) {
                if !g.is_straight() {
                    if g.distance(w) < tight && slant.is_none_or(|s| (s[0] - w[0]).hypot(s[1] - w[1]) > g.distance(w)) {
                        slant = Some(g.nearest(w));
                    }
                    continue;
                }
                let (axis, value) = if g.vertical { (0, w[0]) } else { (1, w[1]) };
                if (value - g.at).abs() < tight && guide[axis].is_none_or(|old| (value - g.at).abs() < (value - old).abs()) {
                    guide[axis] = Some(g.at);
                }
            }
        }
        (guide, slant)
    }

    /// Where the pointer ends up: on what it catches, otherwise on the grid if that is on.
    pub(crate) fn snapped(&self, work: &Work, shown: &ShownState, w: P) -> P {
        let hit = self.smart_snap(work, shown, w);
        self.snap_hit.set(hit);
        let mut p = w;
        let mut free = [true, true];
        if let Some(h) = hit {
            p = h.at;
            free = match h.kind {
                SnapKind::Aligned | SnapKind::Guide => [p[0] == w[0], p[1] == w[1]],
                _ => [false, false],
            };
        }
        if self.snap {
            // On the grid, which counts from the X/Y zero.
            let (step, zero) = (self.grid_steps().0, work.doc.job.origin());
            for axis in 0..2 {
                if free[axis] {
                    p[axis] = zero[axis] + ((p[axis] - zero[axis]) / step).round() * step;
                }
            }
        }
        p
    }

    /// Where a line's next point lands: snapped as any point, then, when no shape's point catches
    /// it, its direction from the last point taken to the nearest multiple of `LINE_ANGLE_STEP`
    /// degrees (0, 15, 30, 45, 90...) within `LINE_ANGLE_CATCH`, keeping its distance along that
    /// direction (the person asked for lines held at 0, 45, 90...). Alt frees it. Also the angle it
    /// was held at.
    pub(crate) fn line_point(&self, work: &Work, shown: &ShownState, w: P, last: Option<P>) -> (P, Option<f64>) {
        let p = self.snapped(work, shown, w);
        let Some(last) = last else { return (p, None) };
        if self.snap_held_off || self.smart_snap(work, shown, w).is_some_and(|h| !matches!(h.kind, SnapKind::Aligned | SnapKind::Guide)) {
            return (p, None);
        }
        let (dx, dy) = (p[0] - last[0], p[1] - last[1]);
        if dx.hypot(dy) < geom::SAME {
            return (p, None);
        }
        let angle = dy.atan2(dx).to_degrees();
        let held = (angle / LINE_ANGLE_STEP).round() * LINE_ANGLE_STEP;
        if (angle - held).abs() > LINE_ANGLE_CATCH {
            return (p, None);
        }
        let (c, s) = (held.to_radians().cos(), held.to_radians().sin());
        let along = dx * c + dy * s;
        (([last[0] + c * along, last[1] + s * along]), Some(held.rem_euclid(360.0)))
    }
}

/// The shapes that can catch the pointer: those shown, without the ones in `skips`.
fn shapes_to_catch<'a>(doc: &'a Doc, skips: &'a [u64]) -> impl Iterator<Item = &'a Vector> + 'a {
    doc.vectors.iter().filter(|v| !skips.contains(&v.id) && doc.sight().shows(v))
}

/// The points worth catching: the sheet's own, and those of the shapes.
fn snap_keys(doc: &Doc, skips: &[u64], long_enough: f64) -> Vec<(P, SnapKind)> {
    // The sheet itself has points worth catching.
    let (jw, jh) = (doc.job.width, doc.job.height);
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
fn sides_near(doc: &Doc, skips: &[u64], w: P, reach: f64) -> Vec<(P, P, u64)> {
    let mut near: Vec<(P, P, u64)> = Vec::new();
    for v in shapes_to_catch(doc, skips) {
        for (a, b) in v.paths.iter().flat_map(|p| p.segments()) {
            if geom::dist2_seg(w, a, b) < reach * reach {
                near.push((a, b, v.id));
                if near.len() >= 256 {
                    break;
                }
            }
        }
    }
    near
}

impl crate::ui::app::App {
    pub(super) fn smart_snap_within(&self, w: P, reach_px: f64) -> Option<SnapHit> {
        self.drawing.view2d.smart_snap_within(&self.work, &self.layout.shown, w, reach_px)
    }

    pub(super) fn any_guide_at(&self, p: egui::Pos2) -> Option<usize> {
        self.drawing.view2d.any_guide_at(&self.work.doc, &self.layout.shown, p)
    }
}

/// What the pointer catches on when shapes don't catch: the guides alone.
fn guides_alone(w: P, guide: [Option<f64>; 2], slant: Option<P>) -> Option<SnapHit> {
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
fn nearest_key(keys: &[(P, SnapKind)], w: P, kinds: &[SnapKind], within: f64) -> Option<SnapHit> {
    let gap = |p: P| (p[0] - w[0]).hypot(p[1] - w[1]);
    keys.iter().filter(|(p, k)| kinds.contains(k) && gap(*p) < within).min_by(|a, b| gap(a.0).total_cmp(&gap(b.0))).map(|(p, k)| SnapHit {
        at: *p,
        kind: *k,
        along: [None, None],
    })
}

/// Where two sides of different shapes cross, nearest the pointer and within its reach.
fn nearest_crossing(near: &[(P, P, u64)], w: P, reach: f64) -> Option<P> {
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
fn lined_up(keys: &[(P, SnapKind)], w: P, tight: f64, guide: [Option<f64>; 2]) -> Option<SnapHit> {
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
