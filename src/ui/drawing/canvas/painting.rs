//! Painting the sheet and, over it, the drawing with everything that goes on top.

use super::grid::paint_grid;
use super::handles::handle_box;
use super::paint_shapes::{paint_issues, paint_model_outline, paint_piece_frames, paint_vectors};
use super::paint_toolpaths::{paint_solid_previews, paint_toolpaths_2d};
use super::paint_tools::{
    paint_curve_fit_preview, paint_drag_box, paint_edit_reticle, paint_node_handles, paint_picked_parts, paint_selection_handles,
    paint_shape_in_progress, paint_tool_previews,
};
use crate::ui::app::{App, LeftForm, Tool2};
use crate::ui::drawing::linetool::paint_line_tool;
use crate::ui::drawing::measure::paint::paint_measure;
use crate::ui::drawing::nodes::picks;
use crate::ui::drawing::pencil::paint_pencil;
use crate::ui::drawing::snap::{paint_guides, paint_snap};
use crate::ui::drawing::{cornerhandle, dimhandle};
use crate::ui::sheets::paint_other_sheets;
use crate::ui::theme;
use crate::ui::toolpaths::nogo::paint_zones;
use egui::{pos2, vec2, Color32, Rect, Stroke};

impl App {
    pub(super) fn paint_sheet(&mut self, ui: &egui::Ui, rect: Rect) {
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, theme::WORKSPACE());
        let (w, h) = (self.work.doc.job.width(), self.work.doc.job.height());
        let sheet = Rect::from_two_pos(self.drawing.view2d.camera.to_screen([0.0, 0.0]), self.drawing.view2d.camera.to_screen([w, h]));
        // Faint lines through the X/Y zero, wherever it has been put.
        let axis = Stroke::new(1.0, theme::CARD());
        let zero = self.drawing.view2d.camera.to_screen(self.work.doc.job.origin());
        painter.line_segment([pos2(rect.left(), zero.y), pos2(rect.right(), zero.y)], axis);
        painter.line_segment([pos2(zero.x, rect.top()), pos2(zero.x, rect.bottom())], axis);
        // The other sheets, greyed beside it.
        let hovered = ui
            .ctx()
            .pointer_hover_pos()
            .filter(|p| rect.contains(*p))
            .and_then(|p| self.drawing.view2d.camera.sheet_at(&self.work.doc, &self.layout, p));
        paint_other_sheets(&self.drawing.view2d.camera, &self.work.doc, &self.layout, &painter, hovered);
        // The sheet lies on the bench.
        painter.rect_filled(sheet.translate(vec2(4.0, 5.0)).expand(1.0), 2.0, Color32::from_rgba_unmultiplied(0, 0, 0, 110));
        painter.rect_filled(sheet, 0.0, theme::SHEET);

        self.drawing.paint_bitmaps(&mut self.work, &self.model3d, ui, &painter);
        if self.drawing.view2d.grid {
            paint_grid(&self.drawing.view2d, &self.work.doc, &painter, rect, sheet);
        }
        if self.layout.shown.model2d && self.work.model.is_some() {
            paint_model_outline(&self.drawing.view2d.camera, &self.work.doc, &painter);
        }

        // The machine's zero: Burin's own mark, a ring on two short axes, X along and Y up, in the
        // orange of its other zero marks.
        let origin = self.work.doc.job.origin();
        let datum = self.drawing.view2d.camera.to_screen(origin);
        let ink = Stroke::new(1.8, theme::ACCENT);
        let halo = Stroke::new(4.0, Color32::from_white_alpha(200));
        for stroke in [halo, ink] {
            painter.line_segment([datum, datum + vec2(14.0, 0.0)], stroke);
            painter.line_segment([datum, datum - vec2(0.0, 14.0)], stroke);
            painter.circle_stroke(datum, 4.5, stroke);
        }
        painter.circle_filled(datum, 1.6, theme::ACCENT);

        if self.layout.shown.toolpaths {
            if self.layout.shown.solid_previews {
                paint_solid_previews(&self.drawing.view2d.camera, &self.work.doc, &painter);
            }
            paint_toolpaths_2d(&self.drawing.view2d.camera, &self.work, &self.machining, &painter);
        }

        self.paint_drawing(ui, &painter, rect, sheet);
        self.drawing.pictures.paint_picture_handles(&self.drawing.picture_handles(&self.work), &painter);
    }

    /// The shapes drawn, and everything that goes over them: their handles, what's being drawn or
    /// measured. `sheet` is where the sheet is in the view, `rect`.
    pub(crate) fn paint_drawing(&self, ui: &egui::Ui, painter: &egui::Painter, rect: Rect, sheet: Rect) {
        if self.layout.shown.vectors {
            paint_vectors(&self.drawing, &self.work, painter, sheet);
            paint_piece_frames(&self.drawing.view2d.camera, &self.work, painter);
        }
        paint_issues(&self.drawing.view2d.camera, &self.drawing.check, painter);
        self.drawing.rules.paint_constraints(&self.work.doc, &self.drawing.view2d.camera, painter);
        paint_guides(&self.drawing.view2d, &self.work.doc, painter, rect);
        paint_zones(&self.drawing.view2d.camera, &self.work.doc, painter);
        paint_snap(&self.drawing, &self.work, painter);
        paint_tool_previews(&self.drawing, painter);

        // Handles of the current tool.
        cornerhandle::paint_corner_handles(&self.drawing, &self.work, painter);
        dimhandle::paint_dimension_handles(&self.drawing, &self.work, painter);
        self.drawing.in_hand.paint_nest_parts(&self.work, &self.drawing.view2d.camera, painter);
        self.drawing.in_hand.paint_curve_text_handle(&self.work, &self.drawing.view2d.camera, painter);
        let draw_open = matches!(self.drawing.in_hand.form, LeftForm::Draw(_));
        if !draw_open && self.drawing.in_hand.tool == Tool2::Select {
            paint_selection_handles(&self.drawing, &self.work, handle_box(&self.work), ui, painter);
        }
        if self.drawing.in_hand.tool == Tool2::Nodes {
            paint_picked_parts(&self.drawing.view2d.camera, &self.drawing.in_hand.tool.picked_part_lines(&self.work), painter);
            paint_node_handles(&self.drawing.view2d.camera, &self.work, &picks::live_picked_nodes(&self.work), painter);
        }

        // What is being drawn right now.
        if let LeftForm::Draw(f) = &self.drawing.in_hand.form {
            paint_shape_in_progress(&self.drawing, &self.work, self.drawing.in_hand.line_tool.bent_line(&f.points), painter);
            paint_line_tool(&self.drawing, &self.work, painter);
        }
        paint_drag_box(&self.drawing.view2d, ui, painter);
        paint_measure(&self.drawing, &self.work, painter);
        paint_pencil(&self.drawing, &self.work, painter);
        self.machining.tp_tools.paint_array_preview(&self.work.doc, &self.drawing.view2d.camera, painter);
        paint_edit_reticle(&self.drawing, &self.work, painter);
        paint_curve_fit_preview(&self.drawing.view2d.camera, &self.shape_windows.curve_fit, painter);
    }
}
