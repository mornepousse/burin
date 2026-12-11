//! The guide lines on the drawing: drawing them, finding one under the pointer, and dragging it.

use super::SnapKind;
use crate::geom::P;
use crate::project::Guide;
use crate::ui::app::*;
use crate::ui::drawing::types::Drag;
use egui::{pos2, Color32, Painter, Rect, Stroke};

impl App {
    /// Draws the guide lines across the view.
    pub(in crate::ui::drawing) fn paint_guides(&self, painter: &Painter, rect: Rect) {
        if !self.layout.shown.guides {
            return;
        }
        let stroke = Stroke::new(1.0, Color32::from_rgb(20, 170, 190));
        let locked = Stroke::new(1.0, Color32::from_rgb(120, 140, 150));
        for g in &self.work.doc.guides {
            let stroke = if g.locked || self.drawing.view2d.guides_locked { locked } else { stroke };
            // In the 3D view, as far as well past the sheet.
            if self.drawing.view2d.lens.is_some() {
                let (o, d) = (g.point(), g.dir());
                let reach = (self.work.doc.job.width + self.work.doc.job.height) * 0.6;
                let mid = [self.work.doc.job.width / 2.0 - o[0], self.work.doc.job.height / 2.0 - o[1]];
                let along = mid[0] * d[0] + mid[1] * d[1];
                let end = |s: f64| self.drawing.view2d.to_screen([o[0] + d[0] * (along + s), o[1] + d[1] * (along + s)]);
                painter.extend(crate::ui::drawing::canvas::dashed_within(
                    &[end(-reach), end(reach)],
                    stroke,
                    8.0,
                    4.0,
                    painter.clip_rect(),
                ));
                continue;
            }
            if !g.is_straight() {
                if let Some(ends) = guide_ends(g, rect, |p| self.drawing.view2d.to_screen(p)) {
                    painter.extend(crate::ui::drawing::canvas::dashed_within(&ends, stroke, 8.0, 4.0, painter.clip_rect()));
                    // The point it turns about.
                    painter.circle_stroke(self.drawing.view2d.to_screen(g.point()), 3.0, stroke);
                }
                continue;
            }
            let ends = if g.vertical {
                // On a pixel's centre, so the thin line keeps its colour.
                let x = self.drawing.view2d.to_screen([g.at, 0.0]).x.round() + 0.5;
                [pos2(x, rect.top()), pos2(x, rect.bottom())]
            } else {
                let y = self.drawing.view2d.to_screen([0.0, g.at]).y.round() + 0.5;
                [pos2(rect.left(), y), pos2(rect.right(), y)]
            };
            painter.extend(crate::ui::drawing::canvas::dashed_within(&ends, stroke, 8.0, 4.0, painter.clip_rect()));
        }
    }

    /// The guide close to a screen position that can be dragged (not locked).
    pub(crate) fn guide_at(&self, p: egui::Pos2) -> Option<usize> {
        if self.drawing.view2d.guides_locked {
            return None;
        }
        self.any_guide_at(p).filter(|i| !self.work.doc.guides[*i].locked)
    }

    /// The guide close to a screen position, locked or not.
    pub(in crate::ui::drawing) fn any_guide_at(&self, p: egui::Pos2) -> Option<usize> {
        if !self.layout.shown.guides {
            return None;
        }
        self.work.doc.guides.iter().position(|g| {
            if !g.is_straight() || self.drawing.view2d.lens.is_some() {
                (g.distance(self.drawing.view2d.to_world(p)) * self.drawing.view2d.scale as f64) < 5.0
            } else if g.vertical {
                (self.drawing.view2d.to_screen([g.at, 0.0]).x - p.x).abs() < 5.0
            } else {
                (self.drawing.view2d.to_screen([0.0, g.at]).y - p.y).abs() < 5.0
            }
        })
    }

    /// Follows a guide being dragged; dropped outside the view, it goes away.
    pub(crate) fn drag_guide(&mut self, index: usize, p: Option<egui::Pos2>, down: bool, view: Rect) {
        let Some(p) = p else { return };
        let world = self.drawing.view2d.to_world(p);
        let (step, zero) = (self.drawing.view2d.grid_steps().0, self.work.doc.job.origin());
        let snap = self.drawing.view2d.snap;
        // It catches on the points of the shapes and of the sheet (corners, middles, centres,
        // crossings) as it goes over them; otherwise on the grid when that is on.
        let hit =
            self.smart_snap(world).filter(|h| matches!(h.kind, SnapKind::Point | SnapKind::Center | SnapKind::Middle | SnapKind::Crossing));
        self.drawing.view2d.snap_hit.set(hit);
        if let Some(g) = self.work.doc.guides.get_mut(index) {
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
            self.drawing.view2d.drag = Drag::None;
            if !view.contains(p) && index < self.work.doc.guides.len() {
                self.work.doc.guides.remove(index);
            }
        }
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
