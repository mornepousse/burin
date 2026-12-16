//! The drawing in the photo form that follows its spacing: the grooves seen end on.

use crate::cam::toolpath;
use crate::i18n::tr;
use crate::ui::theme::{self, ACCENT, MUTED, TEXT};
use crate::ui::toolpaths::profile_diagrams::diagram_box;
use egui::{pos2, Align2, FontId, Pos2, Shape, Stroke, Ui};

/// How many grooves the drawing shows.
const GROOVES: usize = 4;

/// The carved lines cut across: the board's top, the V of the deepest groove and the distance
/// between the lines. Grooves that overlap are drawn crossing, as they cut.
pub(super) fn groove_diagram(ui: &mut Ui, depth: f64, tool_angle: f64, spacing: f64, unit: &str) {
    let Some((painter, r)) = diagram_box(ui) else { return };
    let half = depth.max(0.0) * (tool_angle.to_radians() / 2.0).tan();
    let (top, room) = (r.top() + 14.0, r.height() - 28.0);
    // As large as the width and the height allow, both measured in the form's unit.
    let across = spacing.max(2.0 * half) * (GROOVES as f64 - 0.5) + half;
    let k = ((r.width() as f64 / across.max(1e-9)).min(room as f64 / depth.max(1e-9))) as f32;
    let (s, h, d) = (spacing as f32 * k, half as f32 * k, depth as f32 * k);
    let first = r.left() + (r.width() - s * (GROOVES as f32 - 1.0)) / 2.0;
    painter.line_segment([pos2(r.left(), top), pos2(r.right(), top)], Stroke::new(1.0, MUTED()));
    painter.text(pos2(r.left(), top - 2.0), Align2::LEFT_BOTTOM, tr("top of the board"), FontId::proportional(10.5), MUTED());
    for i in 0..GROOVES {
        let x = first + s * i as f32;
        let v: Vec<Pos2> = vec![pos2(x - h, top), pos2(x, top + d), pos2(x + h, top)];
        painter.add(Shape::line(v, Stroke::new(2.0, ACCENT)));
    }
    // The distance between two lines, written under them.
    let y = top + d + 8.0;
    painter.line_segment([pos2(first, y), pos2(first + s, y)], Stroke::new(1.0, TEXT()));
    painter.text(
        pos2(first + s + 6.0, y),
        Align2::LEFT_CENTER,
        format!("{} {unit}", toolpath::trim((spacing * 1000.0).round() / 1000.0)),
        FontId::proportional(11.0),
        TEXT(),
    );
    if spacing < 2.0 * half - 1e-9 {
        painter.text(pos2(r.right(), r.top()), Align2::RIGHT_TOP, tr("the grooves overlap"), FontId::proportional(10.5), theme::MUTED());
    }
}
