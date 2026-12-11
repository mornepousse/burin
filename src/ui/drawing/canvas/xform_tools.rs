//! The pointer while a form that works on the drawing is open: fillet, trim, distort, rules, dimension.

use super::pointer::PointerNow;
use super::View2dState;
use crate::project::constraints::{drag_element, element_at, Want};
use crate::project::Doc;
use crate::ui::app::{App, DrawingBoard, LeftForm, Work, Xform};
use crate::ui::drawing::types::Drag;
use crate::ui::model::viewprefs::ShownState;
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
                handle_fillet(&mut self.drawing, &mut self.work, response, now, &f, reach);
                true
            }
            Xform::Trim => {
                handle_trim(&mut self.drawing, &mut self.work, ui, response, now, reach);
                true
            }
            Xform::Distort if self.drawing.envelope.as_ref().is_some_and(|e| e.has_handles()) => {
                handle_distort(&mut self.drawing, &mut self.work, &self.layout.shown, response, now);
                true
            }
            Xform::Constraints => {
                handle_rules(&mut self.drawing, &mut self.work, &self.layout.shown, response, now, &f, reach);
                true
            }
            Xform::Dimension => {
                self.drawing.view2d.handle_dimension_tool(&mut self.work, &self.layout.shown, response, now, &f);
                true
            }
            _ => false,
        }
    }
}

impl View2dState {
    fn handle_dimension_tool(
        &mut self,
        work: &mut Work,
        shown: &ShownState,
        response: &egui::Response,
        now: &PointerNow,
        f: &crate::ui::app::XformForm,
    ) {
        if let Some(p) = now.press {
            self.drag = Drag::Measure { start: self.snapped(work, shown, self.to_world(p)) };
        }
        if response.drag_stopped() {
            if let (Drag::Measure { start }, Some(p)) = (self.drag.clone(), now.pointer) {
                let end = self.snapped(work, shown, self.to_world(p));
                crate::ui::drawing::edit::dimensions::add_dimension(work, start, end, f.dim, f);
            }
            self.drag = Drag::None;
        }
    }
}

fn handle_fillet(
    board: &mut DrawingBoard,
    work: &mut Work,
    response: &egui::Response,
    now: &PointerNow,
    f: &crate::ui::app::XformForm,
    reach: f64,
) {
    if response.clicked() {
        if let Some(p) = now.pointer {
            let at = board.view2d.to_world(p);
            // A corner rounded before: put back as it was, or rounded the new way.
            if !crate::ui::drawing::filletmarks::refillet_at(work, &mut board.rules, at, reach, f.distance, f.fillet) {
                crate::ui::drawing::edit::fillets::fillet_at(work, &mut board.rules, at, reach, f.distance, f.fillet);
            }
        }
    }
}

fn handle_trim(board: &mut DrawingBoard, work: &mut Work, ui: &egui::Ui, response: &egui::Response, now: &PointerNow, reach: f64) {
    let (down, shift) = ui.input(|i| (i.pointer.primary_down(), i.modifiers.shift));
    if down && (board.trim_stroke.is_some() || response.is_pointer_button_down_on()) {
        if let Some(p) = now.pointer {
            board.continue_trim_stroke(work, p, shift);
        }
    } else if board.trim_stroke.is_some() {
        board.finish_trim_stroke(work);
    } else if response.clicked() {
        // Pressed and released within one frame.
        if let Some(p) = now.pointer {
            let at = board.view2d.to_world(p);
            crate::ui::drawing::edit::trimming::trim_at(work, &mut board.rules, at, reach, shift);
        }
    }
}

fn handle_distort(board: &mut DrawingBoard, work: &mut Work, shown: &ShownState, response: &egui::Response, now: &PointerNow) {
    if let Some(p) = now.press {
        let Some(corners) = board.envelope.as_ref().map(|e| e.corners) else { return };
        let hit = (0..4).find(|i| (board.view2d.to_screen(corners[*i]) - p).length() < 10.0);
        if let Some(i) = hit {
            board.view2d.drag = Drag::Envelope(i);
        }
    }
    if let (Drag::Envelope(i), Some(p)) = (&board.view2d.drag, now.pointer) {
        let (i, to) = (*i, board.view2d.snapped(work, shown, board.view2d.to_world(p)));
        board.move_envelope_corner(work, i, to);
    }
    if response.drag_stopped() {
        board.view2d.drag = Drag::None;
    }
}

fn handle_rules(
    board: &mut DrawingBoard,
    work: &mut Work,
    shown: &ShownState,
    response: &egui::Response,
    now: &PointerNow,
    f: &crate::ui::app::XformForm,
    reach: f64,
) {
    let (hover, press, pointer) = (now.hover, now.press, now.pointer);
    let want = match (f.smart, f.constraint) {
        (false, Some(kind)) => kind.want(&board.rules.picks),
        _ => Some(Want::Any),
    };
    board.rules.hover_elem = match (want, hover) {
        (Some(w), Some(p)) => element_at(&work.doc, board.view2d.to_world(p), reach, w),
        _ => None,
    };
    // The rules' badges answer to the pointer first.
    let chip_at =
        |view2d: &View2dState, doc: &Doc, at: Pos2| view2d.rule_chips(doc).into_iter().find(|(_, r)| r.contains(at)).map(|(i, _)| i);
    if board.rules.shown {
        if let Some(i) = hover.and_then(|p| chip_at(&board.view2d, &work.doc, p)) {
            board.rules.hover = Some(i);
            board.rules.hover_elem = None;
        }
    }
    // Drag anything to see how the rules let it move.
    if let Some(p) = press {
        let at = board.view2d.to_world(p);
        if let Some(e) = element_at(&work.doc, at, reach, Want::Any) {
            board.rules.selected = None;
            let at = board.view2d.snapped(work, shown, at);
            board.view2d.begin_sketch_drag(work, e, at);
        }
    }
    if let (Drag::Sketch { elem, last }, Some(p)) = (board.view2d.drag.clone(), pointer) {
        let to = board.view2d.snapped(work, shown, board.view2d.to_world(p));
        if to != last {
            drag_element(&mut work.doc, elem, last, to);
            board.view2d.drag = Drag::Sketch { elem, last: to };
        }
        if response.drag_stopped() {
            board.view2d.end_sketch_drag(work);
        }
        return;
    }
    if response.clicked() {
        if let Some(p) = pointer.filter(|p| board.rules.dim_at(&work.doc, &board.view2d, *p).is_none()) {
            if let Some(i) = chip_at(&board.view2d, &work.doc, p).filter(|_| board.rules.shown) {
                board.rules.selected = if board.rules.selected == Some(i) { None } else { Some(i) };
                return;
            }
            board.rules.selected = None;
            board.rules.note = None;
            let at = board.view2d.to_world(p);
            board.rules.sketch_click(work, &mut board.dim, f, at, reach);
        }
    }
}
