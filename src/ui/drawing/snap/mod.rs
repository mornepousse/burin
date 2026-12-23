//! Smart snapping: the pointer catches on what is already drawn, and on guide lines.

use crate::geom::{self, P};
use crate::project::snap::{guides_alone, lined_up, nearest_crossing, nearest_key, nearest_on, sides_near, snap_keys, SnapHit, SnapKind};
use crate::project::Doc;
use crate::ui::app::Work;
use crate::ui::drawing::canvas::View2dState;
use crate::ui::drawing::types::Drag;

mod guide_lines;
mod paint;
#[cfg(test)]
mod tests;

pub(super) use guide_lines::paint_guides;
pub(super) use paint::paint_snap;

/// A line's direction is held at multiples of this many degrees...
const LINE_ANGLE_STEP: f64 = 15.0;

/// ...when within this many degrees of one.
const LINE_ANGLE_CATCH: f64 = 3.0;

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
    pub(crate) fn smart_snap(&self, work: &Work, w: P) -> Option<SnapHit> {
        self.smart_snap_within(work, w, 8.0)
    }

    /// The same, catching within `reach_px` pixels (lines and line-ups a little closer).
    pub(super) fn smart_snap_within(&self, work: &Work, w: P, reach_px: f64) -> Option<SnapHit> {
        if self.snap_held_off {
            return None;
        }
        let px = 1.0 / self.camera.scale as f64;
        let (reach, tight) = (reach_px * px, reach_px * 0.625 * px);
        let (guide, slant) = self.guides_near(&work.doc, w, tight);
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
    fn guides_near(&self, doc: &Doc, w: P, tight: f64) -> ([Option<f64>; 2], Option<P>) {
        let mut guide: [Option<f64>; 2] = [None, None];
        // A guide turned at an angle catches on the nearest point along it.
        let mut slant: Option<P> = None;
        if self.guides_shown {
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

    /// Where the pointer ends up: on what it catches, otherwise on the grid if that is on. Alt
    /// lets it go free of both.
    pub(crate) fn snapped(&self, work: &Work, w: P) -> P {
        let hit = self.smart_snap(work, w);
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
        if self.snap && !self.snap_held_off {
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
    pub(crate) fn line_point(&self, work: &Work, w: P, last: Option<P>) -> (P, Option<f64>) {
        let p = self.snapped(work, w);
        let Some(last) = last else { return (p, None) };
        if self.snap_held_off || self.smart_snap(work, w).is_some_and(|h| !matches!(h.kind, SnapKind::Aligned | SnapKind::Guide)) {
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
