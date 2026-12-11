//! Drawing what the measure tool shows on the drawing.

use super::edge_near;
use super::MeasureMode;
use crate::geom::{piece_of, PieceKind};
use crate::ui::app::{App, Tool2};
use egui::{vec2, Align2, Color32, FontId, Stroke};

impl App {
    /// What the measure tool shows on the drawing: the line between the points, or the piece
    /// clicked, thick, with its ends and its centre.
    pub(in crate::ui::drawing) fn paint_measure(&self, painter: &egui::Painter) {
        if self.drawing.tool != Tool2::Measure {
            return;
        }
        let red = Color32::from_rgb(210, 40, 40);
        self.paint_measure_pointer(painter, red);
        match self.drawing.measure.mode {
            MeasureMode::Points | MeasureMode::Section => {
                self.paint_measured_line(painter, red);
            }
            MeasureMode::Shape => {
                self.paint_inspected_piece(painter);
            }
        }
    }

    /// Where a click of the measure tool would land: a small crosshair, or the piece under the pointer lit faintly.
    fn paint_measure_pointer(&self, painter: &egui::Painter, red: Color32) {
        // Where the pointer's point lands: a smart catch draws its own mark (`paint_snap`); on the
        // grid or free, a small crosshair.
        if self.drawing.measure.mode != MeasureMode::Shape {
            if let Some(c) =
                self.drawing.measure.cursor.filter(|_| self.drawing.view2d.cursor.is_some_and(|w| self.smart_snap(w).is_none()))
            {
                let at = self.drawing.view2d.to_screen(c);
                let ink = Stroke::new(1.2, red);
                painter.line_segment([at - vec2(9.0, 0.0), at - vec2(3.0, 0.0)], ink);
                painter.line_segment([at + vec2(3.0, 0.0), at + vec2(9.0, 0.0)], ink);
                painter.line_segment([at - vec2(0.0, 9.0), at - vec2(0.0, 3.0)], ink);
                painter.line_segment([at + vec2(0.0, 3.0), at + vec2(0.0, 9.0)], ink);
                painter.circle_filled(at, 1.6, red);
            }
        } else if let Some(w) = self.drawing.view2d.cursor {
            // The piece a click would take, lit faintly under the pointer.
            let reach = (8.0 / self.drawing.view2d.scale) as f64;
            let hover = edge_near(self, w, reach).filter(|h| Some(h) != self.drawing.measure.inspected.as_ref());
            if let Some(piece) = hover
                .and_then(|h| self.work.doc.vectors.iter().find(|v| v.id == h.vector).and_then(|v| piece_of(v.paths.get(h.path)?, h.edge)))
            {
                let pts: Vec<egui::Pos2> = piece.pts.iter().map(|q| self.drawing.view2d.to_screen(*q)).collect();
                painter.add(egui::Shape::line(pts, Stroke::new(2.5, crate::ui::theme::ACCENT.gamma_multiply(0.55))));
            }
        }
    }

    /// The line measured between two points, with its two legs and its length.
    fn paint_measured_line(&self, painter: &egui::Painter, red: Color32) {
        if let Some((a, b)) = self.drawing.measure.line {
            let (pa, pb) = (self.drawing.view2d.to_screen(a), self.drawing.view2d.to_screen(b));
            painter.line_segment([pa, pb], Stroke::new(1.5, red));
            if self.drawing.measure.mode == MeasureMode::Points {
                // The two legs, faint: across then up.
                let corner = self.drawing.view2d.to_screen([b[0], a[1]]);
                let faint = Stroke::new(1.0, Color32::from_rgba_unmultiplied(210, 40, 40, 110));
                painter.line_segment([pa, corner], faint);
                painter.line_segment([corner, pb], faint);
            }
            for q in [pa, pb] {
                painter.circle_stroke(q, 3.5, Stroke::new(1.5, red));
            }
            let d = (b[0] - a[0]).hypot(b[1] - a[1]);
            painter.text(
                pb + vec2(8.0, 8.0),
                Align2::LEFT_TOP,
                format!("{d:.4}"),
                FontId::proportional(12.0),
                Color32::from_rgb(170, 20, 20),
            );
        }
    }

    /// The piece clicked, thick, with its ends and, for an arc, its centre.
    fn paint_inspected_piece(&self, painter: &egui::Painter) {
        if let Some(piece) = self.inspected_piece() {
            let pts: Vec<egui::Pos2> = piece.pts.iter().map(|q| self.drawing.view2d.to_screen(*q)).collect();
            painter.add(egui::Shape::line(pts.clone(), Stroke::new(3.0, crate::ui::theme::ACCENT)));
            for q in [pts[0], pts[pts.len() - 1]] {
                painter.circle_filled(q, 3.5, crate::ui::theme::ACCENT);
            }
            if let PieceKind::Arc { c, .. } = piece.kind {
                let cc = self.drawing.view2d.to_screen(c);
                painter.line_segment([cc - vec2(5.0, 0.0), cc + vec2(5.0, 0.0)], Stroke::new(1.5, crate::ui::theme::ACCENT));
                painter.line_segment([cc - vec2(0.0, 5.0), cc + vec2(0.0, 5.0)], Stroke::new(1.5, crate::ui::theme::ACCENT));
            }
        }
    }
}
