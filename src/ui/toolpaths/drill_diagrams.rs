//! The drilling form's drawing: the hole seen from the side, the drill going down in pecks (or in
//! one go), where it backs up to between them, and the pause at the bottom.

use super::profile_diagrams::{diagram_box, round3};
use crate::cam::toolpath::{self, Op};
use crate::i18n::tr;
use crate::ui::theme::{self, ACCENT, MUTED, TEXT};
use egui::{pos2, Align2, FontId, Rect, Shape, Stroke, Ui};

/// The most pecks drawn: more would be a scribble.
const MOST_PECKS: usize = 8;

/// The hole and the drill's route down it, written beside with the values typed.
pub(super) fn peck_diagram(ui: &mut Ui, op: &Op, unit: &str) {
    let Some((painter, r)) = diagram_box(ui) else { return };
    let depth = (op.cut_depth - op.start_depth).abs().max(1e-6);
    let step = if op.peck && op.tool.pass_depth > 0.0 { op.tool.pass_depth.min(depth) } else { depth };
    let (top, bottom) = (r.top() + 14.0, r.bottom() - 6.0);
    let y = |z: f64| top + (z / depth) as f32 * (bottom - top);
    // The hole in the board, narrow, on the left.
    let hole = Rect::from_min_max(pos2(r.left() + 4.0, top), pos2(r.left() + 20.0, bottom));
    painter.rect_filled(
        Rect::from_min_max(pos2(r.left(), top), pos2(r.right(), r.bottom() + 4.0)),
        2.0,
        theme::SHEET_INK.gamma_multiply(0.25),
    );
    painter.rect_filled(hole, 0.0, theme::CARD());
    painter.line_segment([pos2(r.left(), top), pos2(r.right(), top)], Stroke::new(1.0, MUTED()));
    painter.text(pos2(r.right(), top - 2.0), Align2::RIGHT_BOTTOM, tr("Top of the board"), FontId::proportional(10.5), MUTED());
    // Down on one side of the hole, up on the other, so the two read apart.
    let (down, up) = (hole.center().x - 4.0, hole.center().x + 4.0);
    let mut route = vec![pos2(down, top - 8.0)];
    let mut at = 0.0;
    let mut pecks = 0;
    while at < depth - 1e-9 && pecks < MOST_PECKS {
        at = (at + step).min(depth);
        route.push(pos2(down, y(at)));
        pecks += 1;
        if at < depth - 1e-9 {
            // Back up to the start, or just above the last peck.
            let back = if op.retract_to_start { 0.0 } else { (at - op.retract_gap).max(0.0) };
            route.push(pos2(up, y(at)));
            route.push(pos2(up, if op.retract_to_start { top - 8.0 } else { y(back) }));
            route.push(pos2(down, if op.retract_to_start { top - 8.0 } else { y(back) }));
        }
    }
    if pecks >= MOST_PECKS && at < depth {
        route.push(pos2(down, y(depth)));
    }
    painter.add(Shape::line(route, Stroke::new(2.0, ACCENT)));
    let font = FontId::proportional(11.0);
    let left = hole.right() + 8.0;
    let says = if op.peck { tf!("peck: {} {unit}", toolpath::trim(round3(step))) } else { tr("down in one go").to_string() };
    painter.text(pos2(left, y(depth * 0.3)), Align2::LEFT_CENTER, says, font.clone(), TEXT());
    if op.peck {
        let back = if op.retract_to_start { tr("then back up to the start") } else { tr("then back up a little") };
        painter.text(pos2(left, y(depth * 0.3) + 14.0), Align2::LEFT_CENTER, back, FontId::proportional(10.5), MUTED());
    }
    if op.dwell > 0.0 {
        painter.text(pos2(left, y(depth)), Align2::LEFT_CENTER, tf!("pause {} s", toolpath::trim(round3(op.dwell))), font, TEXT());
    }
}
