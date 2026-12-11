//! The pointer while a form that works on the drawing is open: fillet, trim, distort, rules, dimension.

use super::pointer::PointerNow;
use super::View2dState;
use crate::ui::app::{DrawingBoard, LeftForm, Work, Xform, XformForm};
use crate::ui::drawing::types::Drag;

impl DrawingBoard {
    /// The transform forms that work on the drawing area (fillet, trim, distort, rules, dimension).
    /// True when one of them took the pointer.
    pub(super) fn handle_xform_tool(&mut self, work: &mut Work, now: &PointerNow) -> bool {
        let LeftForm::Xform(f) = &self.in_hand.form else { return false };
        let f = f.clone();
        let reach = (8.0 / self.view2d.camera.scale) as f64;
        match f.kind {
            Xform::Fillet => {
                self.handle_fillet(work, now, &f, reach);
                true
            }
            Xform::Trim => {
                self.handle_trim(work, now);
                true
            }
            Xform::Distort if self.distort.envelope.as_ref().is_some_and(|e| e.has_handles()) => {
                self.distort.handle_distort(work, &mut self.view2d, now);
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
