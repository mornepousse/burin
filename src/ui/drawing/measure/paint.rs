//! Drawing what the measure tool shows on the drawing.

use super::{edge_near, MeasureMode, MeasureState};
use crate::geom::{piece_of, PieceKind};
use crate::project::Doc;
use crate::ui::app::{DrawingBoard, Tool2, Work};
use crate::ui::drawing::canvas::View2dState;
use crate::ui::model::viewprefs::ShownState;
use egui::{vec2, Align2, Color32, FontId, Stroke};

impl MeasureState {
    /// The line measured between two points, with its two legs and its length.
    fn paint_measured_line(&self, view2d: &View2dState, painter: &egui::Painter, red: Color32) {
        if let Some((a, b)) = self.line {
            let (pa, pb) = (view2d.to_screen(a), view2d.to_screen(b));
            painter.line_segment([pa, pb], Stroke::new(1.5, red));
            if self.mode == MeasureMode::Points {
                // The two legs, faint: across then up.
                let corner = view2d.to_screen([b[0], a[1]]);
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
    fn paint_inspected_piece(&self, doc: &Doc, view2d: &View2dState, painter: &egui::Painter) {
        if let Some(piece) = self.inspected_piece(doc) {
            let pts: Vec<egui::Pos2> = piece.pts.iter().map(|q| view2d.to_screen(*q)).collect();
            painter.add(egui::Shape::line(pts.clone(), Stroke::new(3.0, crate::ui::theme::ACCENT)));
            for q in [pts[0], pts[pts.len() - 1]] {
                painter.circle_filled(q, 3.5, crate::ui::theme::ACCENT);
            }
            if let PieceKind::Arc { c, .. } = piece.kind {
                let cc = view2d.to_screen(c);
                painter.line_segment([cc - vec2(5.0, 0.0), cc + vec2(5.0, 0.0)], Stroke::new(1.5, crate::ui::theme::ACCENT));
                painter.line_segment([cc - vec2(0.0, 5.0), cc + vec2(0.0, 5.0)], Stroke::new(1.5, crate::ui::theme::ACCENT));
            }
        }
    }
}

/// What the measure tool shows on the drawing: the line between the points, or the piece
/// clicked, thick, with its ends and its centre.
pub(in crate::ui::drawing) fn paint_measure(board: &DrawingBoard, work: &Work, shown: &ShownState, painter: &egui::Painter) {
    if board.tool != Tool2::Measure {
        return;
    }
    let red = Color32::from_rgb(210, 40, 40);
    paint_measure_pointer(board, work, shown, painter, red);
    match board.measure.mode {
        MeasureMode::Points | MeasureMode::Section => {
            board.measure.paint_measured_line(&board.view2d, painter, red);
        }
        MeasureMode::Shape => {
            board.measure.paint_inspected_piece(&work.doc, &board.view2d, painter);
        }
    }
}

/// Where a click of the measure tool would land: a small crosshair, or the piece under the pointer lit faintly.
fn paint_measure_pointer(board: &DrawingBoard, work: &Work, shown: &ShownState, painter: &egui::Painter, red: Color32) {
    // Where the pointer's point lands: a smart catch draws its own mark (`paint_snap`); on the
    // grid or free, a small crosshair.
    if board.measure.mode != MeasureMode::Shape {
        if let Some(c) =
            board.measure.cursor.filter(|_| board.view2d.cursor.is_some_and(|w| board.view2d.smart_snap(work, shown, w).is_none()))
        {
            let at = board.view2d.to_screen(c);
            let ink = Stroke::new(1.2, red);
            painter.line_segment([at - vec2(9.0, 0.0), at - vec2(3.0, 0.0)], ink);
            painter.line_segment([at + vec2(3.0, 0.0), at + vec2(9.0, 0.0)], ink);
            painter.line_segment([at - vec2(0.0, 9.0), at - vec2(0.0, 3.0)], ink);
            painter.line_segment([at + vec2(0.0, 3.0), at + vec2(0.0, 9.0)], ink);
            painter.circle_filled(at, 1.6, red);
        }
    } else if let Some(w) = board.view2d.cursor {
        // The piece a click would take, lit faintly under the pointer.
        let reach = (8.0 / board.view2d.scale) as f64;
        let hover = edge_near(&work.doc, w, reach).filter(|h| Some(h) != board.measure.inspected.as_ref());
        if let Some(piece) =
            hover.and_then(|h| work.doc.vectors.iter().find(|v| v.id == h.vector).and_then(|v| piece_of(v.paths.get(h.path)?, h.edge)))
        {
            let pts: Vec<egui::Pos2> = piece.pts.iter().map(|q| board.view2d.to_screen(*q)).collect();
            painter.add(egui::Shape::line(pts, Stroke::new(2.5, crate::ui::theme::ACCENT.gamma_multiply(0.55))));
        }
    }
}
