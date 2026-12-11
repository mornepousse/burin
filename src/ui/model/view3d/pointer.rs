//! The pointer and the keys in the 3D view: turning, moving and zooming, and removing a loose piece.

use super::projection::Projection;
use crate::ui::app::App;
use egui::{Pos2, Rect, Shape, Stroke};

impl App {
    /// What the mouse does in the view: sculpts, moves the plane or a shape, draws, turns, pans and zooms.
    pub(super) fn view_input(&mut self, ui: &mut egui::Ui, response: &egui::Response, rect: Rect) {
        // While sculpting, the left button sculpts, unless the tool is Twiddle or Alt is held.
        let alt = ui.input(|i| i.modifiers.alt);
        let sculpting = self.model3d.sculpt.as_ref().is_some_and(|s| s.tool != crate::ui::model::sculpt::SculptTool::Twiddle) && !alt;
        if sculpting {
            self.sculpt_with_pointer(ui, response, rect);
        } else if self.drag_plane(ui, response, &Projection::new(self.model3d.cam, rect, self.work.doc.job.width, self.work.doc.job.height))
        {
            // The drag is the cutting plane's.
        } else if self.drag_shape_handles(
            ui,
            response,
            &Projection::new(self.model3d.cam, rect, self.work.doc.job.width, self.work.doc.job.height),
        ) {
            // The drag is a shape's.
        } else if self.draw_in_3d(
            ui,
            response,
            rect,
            Projection::new(self.model3d.cam, rect, self.work.doc.job.width, self.work.doc.job.height),
        ) {
            // The drag is the drawing's.
        } else if response.dragged_by(egui::PointerButton::Primary) {
            self.turn_view(response.drag_delta());
        }
        // While drawing here the left button draws: the wheel's turns the view.
        if self.layout.shown.drawing3d && response.dragged_by(egui::PointerButton::Middle) {
            self.turn_view(response.drag_delta());
        } else if response.dragged_by(egui::PointerButton::Secondary) || response.dragged_by(egui::PointerButton::Middle) {
            self.model3d.cam.pan += response.drag_delta();
        }
        if response.hovered() && !sculpting {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                self.model3d.cam.zoom = (self.model3d.cam.zoom * (scroll * 0.002).exp()).clamp(0.2, 20.0);
            }
        }
    }

    /// While sculpting: the left button sculpts, a ring shows the brush, and the wheel changes its
    /// size or its strength.
    fn sculpt_with_pointer(&mut self, ui: &mut egui::Ui, response: &egui::Response, rect: Rect) {
        let proj = Projection::new(self.model3d.cam, rect, self.work.doc.job.width, self.work.doc.job.height);
        if response.dragged_by(egui::PointerButton::Primary) || response.drag_started_by(egui::PointerButton::Primary) || response.clicked()
        {
            if let Some(p) = response.interact_pointer_pos() {
                let first = response.drag_started_by(egui::PointerButton::Primary) || response.clicked();
                let erase = ui.input(|i| i.modifiers.shift);
                self.sculpt_at(proj.unproject(p), first, erase);
            }
        }
        // The brush, a red ring on the material's top under the pointer.
        if let (Some(p), Some(s)) = (response.hover_pos(), self.model3d.sculpt.as_ref()) {
            let c = proj.unproject(p);
            let r = s.diameter / 2.0;
            let ring: Vec<Pos2> = (0..=48)
                .map(|k| {
                    let a = k as f64 / 48.0 * std::f64::consts::TAU;
                    proj.project((c[0] + r * a.cos()) as f32, (c[1] + r * a.sin()) as f32, 0.0)
                })
                .collect();
            ui.painter().add(Shape::line(ring, Stroke::new(1.5, crate::ui::theme::ERROR)));
        }
        // The wheel changes the brush's size, finer with Ctrl; with Shift, its strength.
        if response.hovered() {
            let (scroll, ctrl, shift) =
                ui.input(|i| (i.smooth_scroll_delta.y + i.smooth_scroll_delta.x, i.modifiers.command, i.modifiers.shift));
            if scroll != 0.0 {
                if let Some(s) = self.model3d.sculpt.as_mut() {
                    if shift {
                        s.strength = (s.strength * (1.0 + scroll as f64 * 0.002)).clamp(0.01, 1.0);
                    } else {
                        let k = if ctrl { 0.0005 } else { 0.002 };
                        s.diameter = (s.diameter * (1.0 + scroll as f64 * k)).max(1e-3);
                    }
                }
            }
        }
    }

    /// A double click removes the loose piece of waste under it.
    pub(super) fn remove_loose_piece(&mut self, response: &egui::Response, proj: &Projection) {
        if response.double_clicked() && self.model3d.replace_below.is_none() {
            if let Some(p) = response.interact_pointer_pos() {
                let at = proj.unproject(p);
                let removed = self.model3d.carve.sim.as_mut().is_some_and(|sim| sim.remove_waste(at[0], at[1]));
                if removed {
                    self.model3d.bump_surface();
                    self.work.notices.status = crate::i18n::tr("Removed the loose piece").into();
                } else {
                    self.work.notices.status = crate::i18n::tr("Only pieces that are cut free can be removed.").into();
                }
            }
        }
    }
}
