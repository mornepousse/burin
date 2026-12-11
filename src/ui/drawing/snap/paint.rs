//! Drawing the point that caught the pointer.

use super::SnapKind;
use crate::ui::app::*;
use crate::ui::drawing::types::Drag;
use egui::{pos2, vec2, Color32, FontId, Painter, Rect, Shape, Stroke};

impl App {
    /// Shows what the pointer is catching on, while drawing or dragging.
    pub(in crate::ui::drawing) fn paint_snap(&self, painter: &Painter) {
        let drawing = matches!(self.drawing.left, LeftForm::Draw(_));
        let dragging = matches!(
            self.drawing.view2d.drag,
            Drag::Move { .. }
                | Drag::Scale { .. }
                | Drag::RotateCentre
                | Drag::Node { .. }
                | Drag::Draw { .. }
                | Drag::Measure { .. }
                | Drag::Envelope(_)
                | Drag::Sketch { .. }
        );
        // The measure tool shows it as soon as the pointer moves, so the first point's catch is seen.
        let measuring = self.drawing.tool == crate::ui::app::Tool2::Measure
            && self.drawing.measure.mode != crate::ui::drawing::measure::MeasureMode::Shape;
        if !(drawing || dragging || measuring) {
            return;
        }
        let Some(cursor) = self.drawing.view2d.cursor else { return };
        let Some(hit) = self.smart_snap(cursor) else { return };
        let colour = Color32::from_rgb(235, 120, 20);
        let stroke = Stroke::new(1.6, colour);
        let at = self.drawing.view2d.to_screen(hit.at);
        for from in hit.along.iter().flatten() {
            painter.extend(crate::ui::drawing::canvas::dashed_within(
                &[self.drawing.view2d.to_screen(*from), at],
                Stroke::new(1.0, colour),
                4.0,
                3.0,
                painter.clip_rect(),
            ));
        }
        let r = 5.0;
        match hit.kind {
            SnapKind::Point => {
                painter.rect_stroke(Rect::from_center_size(at, vec2(r * 2.0, r * 2.0)), 0.0, stroke, egui::StrokeKind::Middle);
            }
            SnapKind::Center => {
                painter.circle_stroke(at, r, stroke);
                painter.circle_filled(at, 1.5, colour);
            }
            SnapKind::Middle => {
                let corners = vec![pos2(at.x, at.y - r), pos2(at.x + r, at.y + r), pos2(at.x - r, at.y + r)];
                painter.add(Shape::closed_line(corners, stroke));
            }
            SnapKind::Crossing => {
                painter.line_segment([at + vec2(-r, -r), at + vec2(r, r)], stroke);
                painter.line_segment([at + vec2(-r, r), at + vec2(r, -r)], stroke);
            }
            SnapKind::Edge => {
                let corners = vec![pos2(at.x, at.y - r), pos2(at.x + r, at.y), pos2(at.x, at.y + r), pos2(at.x - r, at.y)];
                painter.add(Shape::closed_line(corners, stroke));
            }
            SnapKind::Guide | SnapKind::Aligned => {
                painter.line_segment([at + vec2(-r, 0.0), at + vec2(r, 0.0)], stroke);
                painter.line_segment([at + vec2(0.0, -r), at + vec2(0.0, r)], stroke);
            }
        }
        painter.text(at + vec2(9.0, -14.0), egui::Align2::LEFT_BOTTOM, hit.kind.label(), FontId::proportional(11.5), colour);
    }
}
