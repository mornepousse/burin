//! The guide lines on the drawing: drawing them, finding one under the pointer, and dragging it.

use crate::geom::P;
use crate::project::snap::SnapKind;
use crate::project::{Doc, Guide};
use crate::ui::app::Work;
use crate::ui::drawing::canvas::View2dState;
use crate::ui::drawing::types::Drag;
use egui::{pos2, Color32, Painter, Rect, Stroke};

impl View2dState {
    /// The guide close to a screen position that can be dragged (not locked).
    pub(crate) fn guide_at(&self, doc: &Doc, p: egui::Pos2) -> Option<usize> {
        if self.guides_locked {
            return None;
        }
        self.any_guide_at(doc, p).filter(|i| !doc.guides[*i].locked)
    }

    /// The guide close to a screen position, locked or not.
    pub(in crate::ui::drawing) fn any_guide_at(&self, doc: &Doc, p: egui::Pos2) -> Option<usize> {
        if !self.guides_shown {
            return None;
        }
        doc.guides.iter().position(|g| {
            if !g.is_straight() || self.camera.lens.is_some() {
                (g.distance(self.camera.to_world(p)) * self.camera.scale as f64) < 5.0
            } else if g.vertical {
                (self.camera.to_screen([g.at, 0.0]).x - p.x).abs() < 5.0
            } else {
                (self.camera.to_screen([0.0, g.at]).y - p.y).abs() < 5.0
            }
        })
    }

    /// Follows a guide being dragged; dropped outside the view, it goes away.
    pub(crate) fn drag_guide(&mut self, work: &mut Work, index: usize, p: Option<egui::Pos2>, down: bool, view: Rect) {
        let Some(p) = p else { return };
        let world = self.camera.to_world(p);
        let (step, zero) = (self.grid_steps().0, work.doc.job.origin());
        let snap = self.snap && !self.snap_held_off;
        // It catches on the points of the shapes and of the sheet (corners, middles, centres,
        // crossings) as it goes over them; otherwise on the grid when that is on and Alt isn't held.
        let hit = self
            .smart_snap(work, world)
            .filter(|h| matches!(h.kind, SnapKind::Point | SnapKind::Center | SnapKind::Middle | SnapKind::Crossing));
        self.snap_hit.set(hit);
        if let Some(g) = work.doc.guides.get_mut(index) {
            if let Some(h) = hit {
                g.through(h.at);
            } else if !g.is_straight() {
                g.through(world);
            } else {
                let (raw, from) = if g.vertical { (world[0], zero[0]) } else { (world[1], zero[1]) };
                g.at = if snap { from + ((raw - from) / step).round() * step } else { raw };
            }
        }
        if !down {
            self.drag = Drag::None;
            if !view.contains(p) && index < work.doc.guides.len() {
                work.doc.guides.remove(index);
            }
        }
    }
}

/// Draws the guide lines across the view.
pub(in crate::ui::drawing) fn paint_guides(view2d: &View2dState, doc: &Doc, painter: &Painter, rect: Rect) {
    if !view2d.guides_shown {
        return;
    }
    let stroke = Stroke::new(1.0, Color32::from_rgb(20, 170, 190));
    let locked = Stroke::new(1.0, Color32::from_rgb(120, 140, 150));
    for g in &doc.guides {
        let stroke = if g.locked || view2d.guides_locked { locked } else { stroke };
        // In the 3D view, as far as well past the sheet.
        if view2d.camera.lens.is_some() {
            let (o, d) = (g.point(), g.dir());
            let reach = (doc.job.width() + doc.job.height()) * 0.6;
            let mid = [doc.job.width() / 2.0 - o[0], doc.job.height() / 2.0 - o[1]];
            let along = mid[0] * d[0] + mid[1] * d[1];
            let end = |s: f64| view2d.camera.to_screen([o[0] + d[0] * (along + s), o[1] + d[1] * (along + s)]);
            painter.extend(crate::ui::drawing::canvas::dashed_within(&[end(-reach), end(reach)], stroke, 8.0, 4.0, painter.clip_rect()));
            continue;
        }
        if !g.is_straight() {
            if let Some(ends) = guide_ends(g, rect, |p| view2d.camera.to_screen(p)) {
                painter.extend(crate::ui::drawing::canvas::dashed_within(&ends, stroke, 8.0, 4.0, painter.clip_rect()));
                // The point it turns about.
                painter.circle_stroke(view2d.camera.to_screen(g.point()), 3.0, stroke);
            }
            continue;
        }
        let ends = if g.vertical {
            // On a pixel's centre, so the thin line keeps its colour.
            let x = view2d.camera.to_screen([g.at, 0.0]).x.round() + 0.5;
            [pos2(x, rect.top()), pos2(x, rect.bottom())]
        } else {
            let y = view2d.camera.to_screen([0.0, g.at]).y.round() + 0.5;
            [pos2(rect.left(), y), pos2(rect.right(), y)]
        };
        painter.extend(crate::ui::drawing::canvas::dashed_within(&ends, stroke, 8.0, 4.0, painter.clip_rect()));
    }
}

/// Where a guide crosses `rect` (a screen rectangle), given how the world maps to the screen.
fn guide_ends(guide: &Guide, rect: Rect, to_screen: impl Fn(P) -> egui::Pos2) -> Option<[egui::Pos2; 2]> {
    let o = to_screen(guide.point());
    let far = to_screen({
        let (p, d) = (guide.point(), guide.dir());
        [p[0] + d[0], p[1] + d[1]]
    });
    let d = far - o;
    if d.length() < 1e-9 {
        return None;
    }
    let d = d / d.length();
    let reach = rect.width() + rect.height() + (o - rect.center()).length();
    let (a, b) = (o - d * reach, o + d * reach);
    Some([a, b])
}
