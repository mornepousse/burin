//! The plane of Replace Below in the 3D view: where it is, dragging it and painting it.

use crate::ui::app::{Model3d, Work};
use crate::ui::model::view3d::Projection;
use crate::ui::theme;
use egui::{vec2, Color32, Pos2, Shape, Stroke, Ui};

/// Where the plane's outline and handle are on the screen.
struct PlaneSpots {
    corners: [Pos2; 4],
    handle: Pos2,
    /// The middle of the plane on the job.
    mid: [f64; 3],
}

impl Model3d {
    fn plane_spots(&self, work: &Work, proj: &Projection) -> Option<PlaneSpots> {
        let r = self.replace_below.as_ref()?;
        let (lo, hi) = crate::model3d::shaping::extent(&r.was)?;
        let z = r.plane - model_sunk(work);
        let corners =
            [[lo[0], lo[1]], [hi[0], lo[1]], [hi[0], hi[1]], [lo[0], hi[1]]].map(|p| proj.project(p[0] as f32, p[1] as f32, z as f32));
        let handle = corners.iter().copied().max_by(|a, b| a.x.total_cmp(&b.x))?;
        Some(PlaneSpots { corners, handle, mid: [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, z] })
    }

    /// The plane dragged by its handle or set by a double-click: whether the pointer is taken up by that.
    pub(in crate::ui::model) fn drag_plane(&mut self, work: &mut Work, ui: &Ui, response: &egui::Response, proj: &Projection) -> bool {
        let Some(spots) = self.plane_spots(work, proj) else { return false };
        let near = |p: Pos2| (p - spots.handle).length() < 12.0;
        if response.hover_pos().is_some_and(near) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
        }
        if response.double_clicked() {
            let at = response.interact_pointer_pos().and_then(|p| proj.meets(p, work.model.as_ref()?, model_sunk(work)));
            if let (Some(p), Some(r)) = (at, self.replace_below.as_mut()) {
                r.plane = r.heights.sample(p[0], p[1]) as f64;
                self.replace_below_now(work);
            }
            return true;
        }
        let origin = ui.input(|i| i.pointer.press_origin());
        let Some(r) = self.replace_below.as_mut() else { return false };
        if response.drag_started_by(egui::PointerButton::Primary) {
            r.held = origin.filter(|p| near(*p)).map(|p| (p, r.plane));
        }
        let Some((from, was)) = r.held else { return false };
        if let Some(p) = response.interact_pointer_pos() {
            let up = crate::ui::model::shapeform::rise(proj, spots.mid);
            let lifted = ((p - from).dot(up) / up.length_sq().max(1e-6)) as f64;
            let top = r.heights.max() as f64;
            let plane = if up.length() > 1e-3 { (was + lifted).clamp(0.0, top) } else { r.plane };
            if plane != r.plane {
                r.plane = plane;
                self.replace_below_now(work);
            }
        }
        if !response.dragged() {
            if let Some(r) = self.replace_below.as_mut() {
                r.held = None;
            }
        }
        true
    }

    pub(in crate::ui::model) fn paint_plane(&self, work: &Work, painter: &egui::Painter, proj: &Projection) {
        let Some(s) = self.plane_spots(work, proj) else { return };
        let line = Stroke::new(1.5, theme::ACCENT);
        painter.add(Shape::convex_polygon(s.corners.to_vec(), theme::ACCENT.gamma_multiply(0.12), line));
        painter.circle(s.handle, 6.5, Color32::WHITE, line);
        // Two points, up and down: which way it goes.
        for k in [-1.0, 1.0] {
            let tip = s.handle + vec2(0.0, 14.0 * k);
            let foot = tip - vec2(0.0, 5.0 * k);
            painter.add(Shape::convex_polygon(vec![tip, foot - vec2(4.0, 0.0), foot + vec2(4.0, 0.0)], theme::ACCENT, Stroke::NONE));
        }
    }
}

/// How far under the material's top the model's base is.
pub(crate) fn model_sunk(work: &Work) -> f64 {
    let highest = work.model.as_ref().map_or(0.0, |g| g.max() as f64);
    work.doc.machine.model_top(work.doc.job.thickness(), highest)
}
