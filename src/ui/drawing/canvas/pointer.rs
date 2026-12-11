//! What the pointer does on the drawing: each tool and form is asked in turn whether the press, drag or click is its own.

use crate::project::DrawKind;
use crate::ui::app::{App, DrawingBoard, LeftForm, Tool2, Work, Xform};
use crate::ui::drawing::cornerhandle;
use crate::ui::drawing::types::Drag;
use crate::ui::model::viewprefs::ShownState;
use egui::{Pos2, Rect};

/// Where the pointer is in this frame, shared by the steps of `handle_pointer`.
pub(super) struct PointerNow {
    pub(super) hover: Option<Pos2>,
    pub(super) pointer: Option<Pos2>,
    pub(super) press: Option<Pos2>,
}

impl DrawingBoard {
    /// An existing guide can be picked up, unless a tool or a shape comes first.
    fn pick_up_guide(&mut self, work: &mut Work, shown: &ShownState, now: &PointerNow) -> bool {
        if let Some(p) = now.press {
            let free = matches!(self.left, LeftForm::None) && self.tool == Tool2::Select && self.view2d.pick(work, p).is_none();
            if let Some(i) = self.view2d.guide_at(&work.doc, shown, p).filter(|_| free) {
                work.checkpoint();
                self.view2d.drag = Drag::Guide(i);
                return true;
            }
        }
        false
    }

    /// A double click on a guide opens its window, unless a tool or a shape comes first.
    fn open_guide_on_double_click(&mut self, work: &mut Work, shown: &mut ShownState, response: &egui::Response, now: &PointerNow) -> bool {
        if response.double_clicked() && matches!(self.left, LeftForm::None) && self.tool == Tool2::Select {
            if let Some(i) =
                now.pointer.filter(|p| self.view2d.pick(work, *p).is_none()).and_then(|p| self.view2d.any_guide_at(&work.doc, shown, p))
            {
                self.guides.open_window(work, shown, i);
                return true;
            }
        }
        false
    }

    /// Dimension labels: drag to place, click to change the value.
    fn handle_dimension_label(&mut self, work: &mut Work, response: &egui::Response, now: &PointerNow) -> bool {
        if let Drag::DimLabel { index, last } = self.view2d.drag {
            if let Some(p) = now.pointer {
                let d = (p - last) / self.view2d.scale;
                if let Some(c) = work.doc.constraints.get_mut(index) {
                    c.place[0] += d.x as f64;
                    c.place[1] -= d.y as f64;
                }
                self.view2d.drag = Drag::DimLabel { index, last: p };
            }
            if response.drag_stopped() {
                self.view2d.drag = Drag::None;
            }
            return true;
        }
        let trimming = matches!(&self.left, LeftForm::Xform(f) if f.kind == Xform::Trim);
        if let Some(i) = now.press.filter(|_| !trimming).and_then(|p| self.rules.dim_at(&work.doc, &self.view2d, p)) {
            // `i` was found from the press, so there is one.
            self.view2d.drag = Drag::DimLabel { index: i, last: now.press.unwrap() };
            return true;
        }
        // A click on a dimension opens its value to change it.
        if (response.clicked() || response.double_clicked()) && !trimming {
            if let Some(i) = now.pointer.and_then(|p| self.rules.dim_at(&work.doc, &self.view2d, p)) {
                self.dim.open_dimension(work, i);
                return true;
            }
        }
        false
    }
}

impl App {
    pub(super) fn handle_pointer(&mut self, ui: &mut egui::Ui, response: &egui::Response, rect: Rect) {
        let (modifiers, scroll) = ui.input(|i| (i.modifiers, i.smooth_scroll_delta.y));
        let hover = response.hover_pos();
        self.drawing.view2d.cursor = hover.map(|p| self.drawing.view2d.to_world(p));
        self.drawing.view2d.zoom_with_wheel(&self.work.doc.job, hover, scroll);
        if self.drawing.view2d.pan_with_drag(self.drawing.tool, response) {
            return;
        }
        if self.drawing.tool == Tool2::Pan {
            return;
        }
        // A drag is only recognised after some movement, so its start is where the button went down.
        let press = response.drag_started_by(egui::PointerButton::Primary).then(|| ui.input(|i| i.pointer.press_origin())).flatten();
        let pointer = response.interact_pointer_pos().or(hover);
        let now = PointerNow { hover, pointer, press };

        if matches!(self.drawing.view2d.drag, Drag::Guide(_)) {
            return;
        }
        if self.machining.tp_list.placing_tabs && matches!(&self.machining.right, crate::ui::app::RightMode::Op { op, .. } if op.tabs) {
            self.drawing.view2d.place_tabs(&mut self.machining.right, response, press, pointer);
            return;
        }
        if self.drawing.open_guide_on_double_click(&mut self.work, &mut self.layout.shown, response, &now) {
            return;
        }
        if crate::ui::drawing::dimhandle::drag_dimension(&mut self.drawing, &mut self.work, &self.layout.shown, response, pointer, press)
            || self.drawing.drag_curve_text(&mut self.work, response, pointer, press)
            || self.drawing.drag_picture(&mut self.work, &self.layout.shown, response, pointer, press)
        {
            return;
        }
        if self.drawing.pick_up_guide(&mut self.work, &self.layout.shown, &now) {
            return;
        }
        if self.drawing.handle_dimension_label(&mut self.work, response, &now) {
            return;
        }
        // Line tools add a point per click and finish on a double click.
        if matches!(&self.drawing.left, LeftForm::Draw(f) if matches!(f.kind, DrawKind::Polyline | DrawKind::Curve)) {
            self.drawing.handle_line_tool(&mut self.work, &self.layout.shown, ui, response, &now);
            return;
        }
        if self.drawing.handle_xform_tool(&mut self.work, &self.layout.shown, ui, response, &now) {
            return;
        }
        if cornerhandle::drag_corners(&mut self.drawing, &mut self.work, response, pointer, press) {
            return;
        }
        if matches!(&self.drawing.left, LeftForm::Draw(_)) {
            self.handle_draw(response, pointer, press, modifiers.shift);
            return;
        }
        if self.click_other_sheet(response, &now) {
            return;
        }
        match self.drawing.tool {
            Tool2::Measure => {
                let section = self.drawing.handle_measure(&mut self.work, &self.layout.shown, response, pointer, press);
                if let Some((from, to)) = section {
                    self.model3d.make_section(&mut self.work, from, to);
                }
            }
            Tool2::Pencil => self.drawing.handle_pencil(&mut self.work, &self.layout.shown, response, pointer, modifiers.alt),
            Tool2::ZoomBox => self.drawing.handle_zoom_box(&self.work.doc.job, response, pointer, press, rect),
            Tool2::Nodes => self.drawing.handle_nodes(&mut self.work, &self.layout.shown, response, pointer, press),
            Tool2::Select | Tool2::Pan => self.handle_select(response, pointer, press, modifiers.shift),
        }
    }

    /// A click on a greyed sheet works on that sheet; the pointer shows it can be clicked.
    fn click_other_sheet(&mut self, response: &egui::Response, now: &PointerNow) -> bool {
        if self.drawing.tool == Tool2::Select {
            if let Some(k) = now.pointer.and_then(|p| self.drawing.view2d.sheet_at(&self.work.doc, &self.layout, p)) {
                if self.drawing.view2d.pick(&self.work, now.pointer.unwrap_or_default()).is_none() {
                    response.ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    if response.clicked() {
                        self.drawing.show_sheet(&mut self.work, &mut self.model3d, k);
                        self.work.notices.status = tf!("Working on sheet {}.", k + 1);
                        return true;
                    }
                }
            }
        }
        false
    }
}
