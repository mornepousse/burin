//! The pointer on the sheet while the sketch form is open, and on the labels of dimensions.

use super::{rule_chips, RulesState};
use crate::project::constraints::{drag_element, element_at, turn_distance_to_label, Want};
use crate::project::Doc;
use crate::ui::app::{Work, XformForm};
use crate::ui::drawing::canvas::{PointerNow, View2dState};
use crate::ui::drawing::types::Drag;
use egui::Pos2;

impl RulesState {
    /// What the pointer does on the sheet while the sketch form is open: it picks, drags, and chooses the badges.
    pub(in crate::ui::drawing) fn handle_rules(&mut self, work: &mut Work, view2d: &mut View2dState, now: &PointerNow, f: &XformForm) {
        let reach = (8.0 / view2d.camera.scale) as f64;
        let (hover, press, pointer) = (now.hover, now.press, now.pointer);
        let want = match (f.smart, f.constraint) {
            (false, Some(kind)) => kind.want(&self.picks),
            _ => Some(Want::Any),
        };
        self.hover_elem = match (want, hover) {
            (Some(w), Some(p)) => element_at(&work.doc, view2d.camera.to_world(p), reach, w),
            _ => None,
        };
        // The rules' badges answer to the pointer first.
        let chip_at = |view2d: &View2dState, doc: &Doc, at: Pos2| {
            rule_chips(&view2d.camera, doc).into_iter().find(|(_, r)| r.contains(at)).map(|(i, _)| i)
        };
        if self.shown {
            if let Some(i) = hover.and_then(|p| chip_at(view2d, &work.doc, p)) {
                self.hover = Some(i);
                self.hover_elem = None;
            }
        }
        // Drag anything to see how the rules let it move.
        if let Some(p) = press {
            let at = view2d.camera.to_world(p);
            if let Some(e) = element_at(&work.doc, at, reach, Want::Any) {
                self.selected = None;
                let at = view2d.snapped(work, at);
                view2d.begin_sketch_drag(work, e, at);
            }
        }
        if let (Drag::Sketch { elem, last }, Some(p)) = (view2d.drag.clone(), pointer) {
            let to = view2d.snapped(work, view2d.camera.to_world(p));
            if to != last {
                drag_element(&mut work.doc, elem, last, to);
                view2d.drag = Drag::Sketch { elem, last: to };
            }
            if now.response.drag_stopped() {
                view2d.end_sketch_drag(work);
            }
            return;
        }
        if now.response.clicked() {
            if let Some(p) = pointer.filter(|p| self.dim_at(&work.doc, &view2d.camera, *p).is_none()) {
                if let Some(i) = chip_at(view2d, &work.doc, p).filter(|_| self.shown) {
                    self.selected = if self.selected == Some(i) { None } else { Some(i) };
                    return;
                }
                self.selected = None;
                self.note = None;
                let at = view2d.camera.to_world(p);
                self.sketch_click(work, f, at, reach);
            }
        }
    }

    /// Dimension labels: drag to place, click to change the value (but not while `trimming`).
    pub(in crate::ui::drawing) fn handle_dimension_label(
        &mut self,
        work: &mut Work,
        view2d: &mut View2dState,
        now: &PointerNow,
        trimming: bool,
    ) -> bool {
        if let Drag::DimLabel { index, last, start } = view2d.drag {
            if let Some(p) = now.pointer {
                let d = (p - last) / view2d.camera.scale;
                if let Some(c) = work.doc.constraints.get_mut(index) {
                    c.place[0] += d.x as f64;
                    c.place[1] -= d.y as f64;
                }
                // With Alt held, where the text goes says which way a distance between two points
                // measures; without it, the text only moves.
                let alt = now.response.ctx.input(|i| i.modifiers.alt);
                let mut turned = work.doc.clone();
                if alt && turn_distance_to_label(&mut turned, index, view2d.camera.to_world(p)) {
                    work.checkpoint();
                    work.doc = turned;
                    self.failed_print = None;
                    work.notices.status = tf!("Now a {}.", work.doc.constraints[index].kind.name().to_lowercase());
                }
                view2d.drag = Drag::DimLabel { index, last: p, start };
            }
            if now.response.drag_stopped() || now.response.clicked() {
                view2d.drag = Drag::None;
                // Hardly moved: it was a click. A relation's badge is chosen (or let go).
                let still = now.pointer.is_none_or(|p| (p - start).length() < 3.0);
                if still && work.doc.constraints.get(index).is_some_and(|c| !c.kind.has_value()) {
                    self.selected = if self.selected == Some(index) { None } else { Some(index) };
                }
            }
            return true;
        }
        if let Some((i, press)) =
            now.press.filter(|_| !trimming).and_then(|p| self.label_or_badge_at(&work.doc, &view2d.camera, p).map(|i| (i, p)))
        {
            view2d.drag = Drag::DimLabel { index: i, last: press, start: press };
            return true;
        }
        // A click on a dimension opens its value to change it.
        if (now.response.clicked() || now.response.double_clicked()) && !trimming {
            if let Some(i) = now.pointer.and_then(|p| self.dim_at(&work.doc, &view2d.camera, p)) {
                self.dim.open_dimension(work, i);
                return true;
            }
            // A click on a relation's badge chooses it (or lets it go).
            if let Some(i) = now.pointer.and_then(|p| self.label_or_badge_at(&work.doc, &view2d.camera, p)) {
                self.selected = if self.selected == Some(i) { None } else { Some(i) };
                return true;
            }
        }
        false
    }
}
