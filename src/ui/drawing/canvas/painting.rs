//! Painting the sheet and, over it, the drawing with everything that goes on top.

use crate::ui::app::{App, LeftForm, Tool2};
use crate::ui::drawing::snap::{paint_guides, paint_snap};
use crate::ui::theme;
use egui::{pos2, vec2, Color32, Rect, Stroke};

impl App {
    pub(super) fn paint_sheet(&mut self, ui: &egui::Ui, rect: Rect) {
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, theme::WORKSPACE());
        let (w, h) = (self.work.doc.job.width, self.work.doc.job.height);
        let sheet = Rect::from_two_pos(self.drawing.view2d.to_screen([0.0, 0.0]), self.drawing.view2d.to_screen([w, h]));
        // Faint lines through the origin, as in the pictures.
        let axis = Stroke::new(1.0, theme::CARD());
        let zero = self.drawing.view2d.to_screen([0.0, 0.0]);
        painter.line_segment([pos2(rect.left(), zero.y), pos2(rect.right(), zero.y)], axis);
        painter.line_segment([pos2(zero.x, rect.top()), pos2(zero.x, rect.bottom())], axis);
        // The other sheets, greyed beside it.
        let hovered = ui.ctx().pointer_hover_pos().filter(|p| rect.contains(*p)).and_then(|p| self.sheet_at(p));
        self.paint_other_sheets(&painter, hovered);
        // The sheet lies on the bench.
        painter.rect_filled(sheet.translate(vec2(4.0, 5.0)).expand(1.0), 2.0, Color32::from_rgba_unmultiplied(0, 0, 0, 110));
        painter.rect_filled(sheet, 0.0, theme::SHEET);

        self.paint_bitmaps(ui, &painter);
        if self.drawing.view2d.grid {
            self.paint_grid(&painter, rect, sheet);
        }
        if self.layout.shown.model2d {
            if let Some(model) = &self.work.model {
                self.paint_model_outline(&painter, model);
            }
        }

        // The machine's zero: Burin's own mark, a ring on two short axes, X along and Y up, in the
        // orange of its other zero marks.
        let origin = self.work.doc.job.origin();
        let datum = self.drawing.view2d.to_screen(origin);
        let ink = Stroke::new(1.8, theme::ACCENT);
        let halo = Stroke::new(4.0, Color32::from_white_alpha(200));
        for stroke in [halo, ink] {
            painter.line_segment([datum, datum + vec2(14.0, 0.0)], stroke);
            painter.line_segment([datum, datum - vec2(0.0, 14.0)], stroke);
            painter.circle_stroke(datum, 4.5, stroke);
        }
        painter.circle_filled(datum, 1.6, theme::ACCENT);

        if self.layout.shown.toolpaths {
            self.paint_toolpaths_2d(&painter);
        }

        self.paint_drawing(ui, &painter, rect, sheet);
        self.paint_picture_handles(&painter);
    }

    /// The shapes drawn, and everything that goes over them: their handles, what's being drawn or
    /// measured. `sheet` is where the sheet is in the view, `rect`.
    pub(crate) fn paint_drawing(&self, ui: &egui::Ui, painter: &egui::Painter, rect: Rect, sheet: Rect) {
        if self.layout.shown.vectors {
            self.paint_vectors(painter, sheet);
            self.paint_piece_frames(painter);
        }
        self.paint_issues(painter);
        self.paint_constraints(painter);
        paint_guides(&self.drawing.view2d, &self.work.doc, &self.layout.shown, painter, rect);
        self.paint_zones(painter);
        paint_snap(&self.drawing, &self.work, &self.layout.shown, painter);
        self.paint_tool_previews(painter);

        // Handles of the current tool.
        self.paint_corner_handles(painter);
        self.paint_dimension_handles(painter);
        self.paint_nest_parts(painter);
        self.paint_curve_text_handle(painter);
        let draw_open = matches!(self.drawing.left, LeftForm::Draw(_));
        if !draw_open && self.drawing.tool == Tool2::Select {
            self.paint_selection_handles(ui, painter);
        }
        if self.drawing.tool == Tool2::Nodes {
            self.paint_node_handles(painter);
        }

        // What is being drawn right now.
        if let LeftForm::Draw(f) = &self.drawing.left {
            self.paint_shape_in_progress(painter, f);
        }
        self.paint_drag_box(ui, painter);
        self.paint_measure(painter);
        self.paint_pencil(painter);
        self.paint_array_preview(painter);
        self.paint_edit_reticle(painter);
        self.paint_curve_fit_preview(painter);
    }
}
