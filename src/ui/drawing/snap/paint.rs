//! Drawing the point that caught the pointer.

use crate::geom::P;
use crate::project::snap::{SnapHit, SnapKind};
use crate::project::Prim;
use crate::ui::app::{DrawingBoard, LeftForm, Work};
use crate::ui::drawing::canvas::Camera2d;
use crate::ui::drawing::types::Drag;
use egui::{pos2, vec2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke};

/// Shows what the pointer is catching on, while drawing or dragging.
pub(in crate::ui::drawing) fn paint_snap(board: &DrawingBoard, work: &Work, painter: &Painter) {
    let colour = Color32::from_rgb(235, 120, 20);
    // A point of a shape held with Shift: what it lines up with on its own shape.
    if let Some((held, along)) = held_point_lined_up(&board.view2d.drag, work) {
        let hit = SnapHit { at: held, kind: SnapKind::Aligned, along };
        paint_hit(&board.view2d.camera, painter, hit, colour);
        return;
    }
    let drawing = matches!(board.in_hand.form, LeftForm::Draw(_));
    let dragging = matches!(
        board.view2d.drag,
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
    let measuring =
        board.in_hand.tool == crate::ui::app::Tool2::Measure && board.measure.mode != crate::ui::drawing::measure::MeasureMode::Shape;
    if !(drawing || dragging || measuring) {
        return;
    }
    let Some(cursor) = board.view2d.cursor else { return };
    let Some(hit) = board.view2d.smart_snap(work, cursor) else { return };
    paint_hit(&board.view2d.camera, painter, hit, colour);
}

/// The point the node tool is dragging and what it is lined up with, when Shift lines it up.
fn held_point_lined_up(drag: &Drag, work: &Work) -> Option<(P, [Option<P>; 2])> {
    let (id, lined_up) = match drag {
        Drag::Node { id, lined_up, .. } | Drag::Handle { id, lined_up, .. } => (*id, *lined_up),
        _ => return None,
    };
    if lined_up == [None, None] {
        return None;
    }
    let v = work.doc.vectors.iter().find(|v| v.id() == id)?;
    let held = match (drag, v.prim()) {
        (Drag::Handle { anchor, .. }, Prim::Bezier { anchors, .. }) => anchors.get(*anchor)?.at,
        (Drag::Node { path, index, .. }, _) => *v.paths.get(*path)?.pts.get(*index)?,
        _ => return None,
    };
    Some((held, lined_up))
}

/// Draws a catch: dashed lines from what it lines up with, its mark and its name.
fn paint_hit(camera: &Camera2d, painter: &Painter, hit: SnapHit, colour: Color32) {
    let stroke = Stroke::new(1.6, colour);
    let at = camera.to_screen(hit.at);
    for from in hit.along.iter().flatten() {
        painter.extend(crate::ui::drawing::canvas::dashed_within(
            &[camera.to_screen(*from), at],
            Stroke::new(1.0, colour),
            4.0,
            3.0,
            painter.clip_rect(),
        ));
    }
    snap_mark(painter, at, hit.kind, stroke, colour);
    painter.text(at + vec2(9.0, -14.0), egui::Align2::LEFT_BOTTOM, hit.kind.label(), FontId::proportional(11.5), colour);
}

/// The mark of a kind of catch at `at` on the screen: a square on a point, a ring on a centre, a
/// triangle on a middle, a cross on a crossing, a diamond on a side, a plus on a guide.
fn snap_mark(painter: &Painter, at: Pos2, kind: SnapKind, stroke: Stroke, colour: Color32) {
    let r = 5.0;
    match kind {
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
}
