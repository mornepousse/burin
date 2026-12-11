//! The pointer while a form that works on the drawing is open: fillet, trim, distort, rules, dimension.

use super::pointer::PointerNow;
use crate::project::constraints::{drag_element, element_at, Want};
use crate::ui::app::{App, LeftForm, Xform};
use crate::ui::drawing::types::Drag;
use egui::Pos2;

impl App {
    /// The transform forms that work on the drawing area (fillet, trim, distort, rules, dimension).
    /// True when one of them took the pointer.
    pub(super) fn handle_xform_tool(&mut self, ui: &egui::Ui, response: &egui::Response, now: &PointerNow) -> bool {
        let LeftForm::Xform(f) = &self.drawing.left else { return false };
        let f = f.clone();
        let reach = (8.0 / self.drawing.view2d.scale) as f64;
        match f.kind {
            Xform::Fillet => {
                self.handle_fillet(response, now, &f, reach);
                true
            }
            Xform::Trim => {
                self.handle_trim(ui, response, now, reach);
                true
            }
            Xform::Distort if self.drawing.envelope.as_ref().is_some_and(|e| e.has_handles()) => {
                self.handle_distort(response, now);
                true
            }
            Xform::Constraints => {
                self.handle_rules(response, now, &f, reach);
                true
            }
            Xform::Dimension => {
                self.handle_dimension_tool(response, now, &f);
                true
            }
            _ => false,
        }
    }

    fn handle_fillet(&mut self, response: &egui::Response, now: &PointerNow, f: &crate::ui::app::XformForm, reach: f64) {
        if response.clicked() {
            if let Some(p) = now.pointer {
                let at = self.drawing.view2d.to_world(p);
                // A corner rounded before: put back as it was, or rounded the new way.
                if !self.refillet_at(at, reach, f.distance, f.fillet) {
                    self.fillet_at(at, reach, f.distance, f.fillet);
                }
            }
        }
    }

    fn handle_trim(&mut self, ui: &egui::Ui, response: &egui::Response, now: &PointerNow, reach: f64) {
        let (down, shift) = ui.input(|i| (i.pointer.primary_down(), i.modifiers.shift));
        if down && (self.drawing.trim_stroke.is_some() || response.is_pointer_button_down_on()) {
            if let Some(p) = now.pointer {
                self.continue_trim_stroke(p, shift);
            }
        } else if self.drawing.trim_stroke.is_some() {
            self.drawing.finish_trim_stroke(&mut self.work);
        } else if response.clicked() {
            // Pressed and released within one frame.
            if let Some(p) = now.pointer {
                let at = self.drawing.view2d.to_world(p);
                self.trim_at(at, reach, shift);
            }
        }
    }

    fn handle_distort(&mut self, response: &egui::Response, now: &PointerNow) {
        if let Some(p) = now.press {
            let Some(corners) = self.drawing.envelope.as_ref().map(|e| e.corners) else { return };
            let hit = (0..4).find(|i| (self.drawing.view2d.to_screen(corners[*i]) - p).length() < 10.0);
            if let Some(i) = hit {
                self.drawing.view2d.drag = Drag::Envelope(i);
            }
        }
        if let (Drag::Envelope(i), Some(p)) = (&self.drawing.view2d.drag, now.pointer) {
            let (i, to) = (*i, self.drawing.view2d.snapped(&self.work, &self.layout.shown, self.drawing.view2d.to_world(p)));
            self.drawing.move_envelope_corner(&mut self.work, i, to);
        }
        if response.drag_stopped() {
            self.drawing.view2d.drag = Drag::None;
        }
    }

    fn handle_rules(&mut self, response: &egui::Response, now: &PointerNow, f: &crate::ui::app::XformForm, reach: f64) {
        let (hover, press, pointer) = (now.hover, now.press, now.pointer);
        let want = match (f.smart, f.constraint) {
            (false, Some(kind)) => kind.want(&self.drawing.rules.picks),
            _ => Some(Want::Any),
        };
        self.drawing.rules.hover_elem = match (want, hover) {
            (Some(w), Some(p)) => element_at(&self.work.doc, self.drawing.view2d.to_world(p), reach, w),
            _ => None,
        };
        // The rules' badges answer to the pointer first.
        let chip_at =
            |app: &App, at: Pos2| app.drawing.view2d.rule_chips(&app.work.doc).into_iter().find(|(_, r)| r.contains(at)).map(|(i, _)| i);
        if self.drawing.rules.shown {
            if let Some(i) = hover.and_then(|p| chip_at(self, p)) {
                self.drawing.rules.hover = Some(i);
                self.drawing.rules.hover_elem = None;
            }
        }
        // Drag anything to see how the rules let it move.
        if let Some(p) = press {
            let at = self.drawing.view2d.to_world(p);
            if let Some(e) = element_at(&self.work.doc, at, reach, Want::Any) {
                self.drawing.rules.selected = None;
                let at = self.drawing.view2d.snapped(&self.work, &self.layout.shown, at);
                self.drawing.view2d.begin_sketch_drag(&mut self.work, e, at);
            }
        }
        if let (Drag::Sketch { elem, last }, Some(p)) = (self.drawing.view2d.drag.clone(), pointer) {
            let to = self.drawing.view2d.snapped(&self.work, &self.layout.shown, self.drawing.view2d.to_world(p));
            if to != last {
                drag_element(&mut self.work.doc, elem, last, to);
                self.drawing.view2d.drag = Drag::Sketch { elem, last: to };
            }
            if response.drag_stopped() {
                self.drawing.view2d.end_sketch_drag(&mut self.work);
            }
            return;
        }
        if response.clicked() {
            if let Some(p) = pointer.filter(|p| self.drawing.rules.dim_at(&self.work.doc, &self.drawing.view2d, *p).is_none()) {
                if let Some(i) = chip_at(self, p).filter(|_| self.drawing.rules.shown) {
                    self.drawing.rules.selected = if self.drawing.rules.selected == Some(i) { None } else { Some(i) };
                    return;
                }
                self.drawing.rules.selected = None;
                self.drawing.rules.note = None;
                let at = self.drawing.view2d.to_world(p);
                self.drawing.rules.sketch_click(&mut self.work, &mut self.drawing.dim, f, at, reach);
            }
        }
    }

    fn handle_dimension_tool(&mut self, response: &egui::Response, now: &PointerNow, f: &crate::ui::app::XformForm) {
        if let Some(p) = now.press {
            self.drawing.view2d.drag =
                Drag::Measure { start: self.drawing.view2d.snapped(&self.work, &self.layout.shown, self.drawing.view2d.to_world(p)) };
        }
        if response.drag_stopped() {
            if let (Drag::Measure { start }, Some(p)) = (self.drawing.view2d.drag.clone(), now.pointer) {
                let end = self.drawing.view2d.snapped(&self.work, &self.layout.shown, self.drawing.view2d.to_world(p));
                self.add_dimension(start, end, f.dim, f);
            }
            self.drawing.view2d.drag = Drag::None;
        }
    }
}
