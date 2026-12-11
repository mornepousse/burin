//! The pointer while a form that works on the drawing is open: fillet, trim, distort, rules, dimension.

use super::pointer::PointerNow;
use super::View2dState;
use crate::ui::app::{DrawingBoard, LeftForm, Work, Xform, XformForm};
use crate::ui::drawing::types::Drag;

impl DrawingBoard {
    /// The transform forms that work on the drawing area (fillet, trim, distort, rules, dimension).
    /// True when one of them took the pointer.
    pub(super) fn handle_xform_tool(&mut self, work: &mut Work, ui: &egui::Ui, now: &PointerNow) -> bool {
        let LeftForm::Xform(f) = &self.in_hand.form else { return false };
        let f = f.clone();
        let reach = (8.0 / self.view2d.camera.scale) as f64;
        match f.kind {
            Xform::Fillet => {
                self.handle_fillet(work, now, &f, reach);
                true
            }
            Xform::Trim => {
                self.handle_trim(work, ui, now, reach);
                true
            }
            Xform::Distort if self.distort.envelope.as_ref().is_some_and(|e| e.has_handles()) => {
                self.handle_distort(work, now);
                true
            }
            Xform::Constraints => {
                self.rules.handle_rules(work, &mut self.view2d, now, &f);
                true
            }
            Xform::Dimension => {
                self.view2d.handle_dimension_tool(work, now, &f);
                true
            }
            _ => false,
        }
    }

    fn handle_distort(&mut self, work: &mut Work, now: &PointerNow) {
        if let Some(p) = now.press {
            let Some(corners) = self.distort.envelope.as_ref().map(|e| e.corners) else { return };
            let hit = (0..4).find(|i| (self.view2d.camera.to_screen(corners[*i]) - p).length() < 10.0);
            if let Some(i) = hit {
                self.view2d.drag = Drag::Envelope(i);
            }
        }
        if let (Drag::Envelope(i), Some(p)) = (&self.view2d.drag, now.pointer) {
            let (i, to) = (*i, self.view2d.snapped(work, self.view2d.camera.to_world(p)));
            self.distort.move_envelope_corner(work, i, to);
        }
        if now.response.drag_stopped() {
            self.view2d.drag = Drag::None;
        }
    }

    fn handle_fillet(&mut self, work: &mut Work, now: &PointerNow, f: &XformForm, reach: f64) {
        if now.response.clicked() {
            if let Some(p) = now.pointer {
                let at = self.view2d.camera.to_world(p);
                // A corner rounded before: put back as it was, or rounded the new way.
                if !crate::ui::drawing::filletmarks::refillet_at(work, &mut self.rules, at, reach, f.distance, f.fillet) {
                    crate::ui::drawing::edit::fillets::fillet_at(work, &mut self.rules, at, reach, f.distance, f.fillet);
                }
            }
        }
    }

    fn handle_trim(&mut self, work: &mut Work, ui: &egui::Ui, now: &PointerNow, reach: f64) {
        let (down, shift) = ui.input(|i| (i.pointer.primary_down(), i.modifiers.shift));
        if down && (self.trim_stroke.is_some() || now.response.is_pointer_button_down_on()) {
            if let Some(p) = now.pointer {
                self.continue_trim_stroke(work, p, shift);
            }
        } else if self.trim_stroke.is_some() {
            self.finish_trim_stroke(work);
        } else if now.response.clicked() {
            // Pressed and released within one frame.
            if let Some(p) = now.pointer {
                let at = self.view2d.camera.to_world(p);
                crate::ui::drawing::edit::trimming::trim_at(work, &mut self.rules, at, reach, shift);
            }
        }
    }
}

impl View2dState {
    fn handle_dimension_tool(&mut self, work: &mut Work, now: &PointerNow, f: &XformForm) {
        if let Some(p) = now.press {
            self.drag = Drag::Measure { start: self.snapped(work, self.camera.to_world(p)) };
        }
        if now.response.drag_stopped() {
            if let (Drag::Measure { start }, Some(p)) = (self.drag.clone(), now.pointer) {
                let end = self.snapped(work, self.camera.to_world(p));
                crate::ui::drawing::edit::dimensions::add_dimension(work, start, end, f.dim, f);
            }
            self.drag = Drag::None;
        }
    }
}
