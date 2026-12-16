//! Small drawings of how an area is cleared, from above: rings or rows as far apart as the
//! stepover, a pass round the wall, and the ramp seen from the side. They follow the values typed
//! and show what happens even while a box is unticked.

use super::profile_diagrams::{diagram_box, round3};
use crate::cam::toolpath::{self, Op, ProfilePass};
use crate::i18n::tr;
use crate::ui::theme::{self, ACCENT, MUTED, TEXT};
use egui::{pos2, vec2, Align2, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Ui};

/// How wide the tool is drawn, in points: the stepover and the allowances are drawn in proportion.
const TOOL_DOT: f32 = 14.0;

/// The closest the rows or rings are drawn, in points, however small the stepover: closer, they blur.
const CLOSEST: f32 = 3.0;

/// The room under a drawing kept for its words, in points.
const WORDS_ROOM: f32 = 13.0;

/// How the area is gone over.
#[derive(Clone, Copy)]
enum Way {
    /// Rings that follow the outline, from the wall in.
    Rings,
    /// Rings with the first one made of small loops: the cutter never bites more than the stepover.
    Loops,
    /// Straight rows back and forth.
    Rows { angle: f64, second: bool, wall: ProfilePass, allowance: f64 },
    /// Only the line itself, as an outline engraving.
    Outline,
}

/// A pocket from above, cleared the way the form says, with the stepover written under it.
pub(super) fn pocket_diagram(ui: &mut Ui, op: &Op, unit: &str) {
    let way = if op.adaptive {
        Way::Loops
    } else if op.raster {
        Way::Rows { angle: op.raster_angle, second: op.raster_second, wall: op.profile_pass, allowance: op.raster_allowance }
    } else {
        Way::Rings
    };
    area_diagram(ui, op, unit, way);
}

/// An engraved shape from above: its outline followed, or its inside filled with rings or hatching.
pub(super) fn engrave_diagram(ui: &mut Ui, op: &Op, unit: &str) {
    let way = if !op.fill {
        Way::Outline
    } else if op.hatch {
        Way::Rows { angle: op.raster_angle, second: op.cross_hatch, wall: ProfilePass::None, allowance: 0.0 }
    } else {
        Way::Rings
    };
    area_diagram(ui, op, unit, way);
}

fn area_diagram(ui: &mut Ui, op: &Op, unit: &str, way: Way) {
    let Some((painter, r)) = diagram_box(ui) else { return };
    let room = Rect::from_min_max(r.min, pos2(r.max.x, r.max.y - WORDS_ROOM));
    let dia = op.tool.dia.max(1e-6);
    let step = if op.stepover > 0.0 { op.stepover } else { op.tool.dia * op.tool.stepover };
    let scale = TOOL_DOT / dia as f32;
    let step_pts = (step as f32 * scale).clamp(CLOSEST, 60.0);
    painter.rect_filled(room, 3.0, theme::SHEET_INK.gamma_multiply(0.25));
    painter.rect_stroke(room, 3.0, Stroke::new(1.5, theme::CUT), StrokeKind::Inside);
    let tool_at = room.min + vec2(TOOL_DOT / 2.0, TOOL_DOT / 2.0);
    match way {
        Way::Outline => {
            painter.add(Shape::line(ring(room), Stroke::new(2.0, ACCENT)));
        }
        Way::Rings => rings(&painter, room, step_pts, false),
        Way::Loops => rings(&painter, room, step_pts, true),
        Way::Rows { angle, second, wall, allowance } => {
            // The pass round the wall, and the rows stopping short of it by their allowance.
            let wall_ring = room.shrink(TOOL_DOT / 2.0);
            let kept = if wall == ProfilePass::None { 0.0 } else { allowance as f32 * scale };
            let inside = wall_ring.shrink(kept.max(0.0).min(wall_ring.height() / 2.0 - 1.0));
            if wall != ProfilePass::None {
                painter.add(Shape::dashed_line(&ring(wall_ring), Stroke::new(1.2, ACCENT.gamma_multiply(0.7)), 4.0, 3.0));
            }
            rows(&painter, inside, step_pts, angle, false);
            if second {
                rows(&painter, inside, step_pts, angle + 90.0, true);
            }
        }
    }
    painter.circle_stroke(tool_at, TOOL_DOT / 2.0, Stroke::new(1.0, TEXT()));
    let font = FontId::proportional(10.5);
    let words = match way {
        Way::Outline => tr("the tool follows the line").to_string(),
        _ => {
            tf!("stepover: {} {unit}", toolpath::trim(round3(step)))
        }
    };
    painter.text(pos2(r.left(), r.bottom()), Align2::LEFT_BOTTOM, words, font.clone(), MUTED());
    if let Way::Rows { angle, .. } = way {
        painter.text(pos2(r.right(), r.bottom()), Align2::RIGHT_BOTTOM, format!("{}°", toolpath::trim(angle)), font, MUTED());
    }
}

/// A rectangle's outline as a closed line.
fn ring(r: Rect) -> Vec<Pos2> {
    vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()]
}

/// Rings from the wall in, a stepover apart; the first made of loops when asked.
fn rings(painter: &Painter, room: Rect, step: f32, loops: bool) {
    let mut inset = TOOL_DOT / 2.0;
    for k in 0..16 {
        let r = room.shrink(inset);
        if r.width() < 2.0 || r.height() < 2.0 {
            break;
        }
        let line = if loops && k == 0 { looped(&ring(r)) } else { ring(r) };
        painter.add(Shape::line(line, Stroke::new(1.5, ACCENT)));
        inset += step;
    }
}

/// A line walked along with small circles on top of the walk: the tool's loops.
fn looped(line: &[Pos2]) -> Vec<Pos2> {
    const PERIOD: f32 = 10.0;
    const RADIUS: f32 = 3.0;
    let mut out = Vec::new();
    let mut walked = 0.0;
    for pair in line.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let length = (b - a).length();
        let n = (length / 1.5).ceil().max(1.0) as usize;
        for i in 0..n {
            let at = a + (b - a) * (i as f32 / n as f32);
            let turn = (walked + length * i as f32 / n as f32) / PERIOD * std::f32::consts::TAU;
            out.push(at + vec2(turn.cos() - 1.0, turn.sin()) * RADIUS);
        }
        walked += length;
    }
    out
}

/// Rows at an angle (degrees from the horizontal), `step` apart, joined back and forth.
fn rows(painter: &Painter, room: Rect, step: f32, angle: f64, dashed: bool) {
    let a = angle.to_radians() as f32;
    let (along, across) = (vec2(a.cos(), -a.sin()), vec2(a.sin(), a.cos()));
    let reach = room.size().length() / 2.0;
    let count = (reach / step).floor() as i32;
    let mut line = Vec::new();
    let mut back = false;
    for i in -count..=count {
        let from = room.center() + across * (i as f32 * step);
        let Some((p, q)) = clip(room, from - along * reach, from + along * reach) else { continue };
        if back {
            line.extend([q, p]);
        } else {
            line.extend([p, q]);
        }
        back = !back;
    }
    let stroke = Stroke::new(1.5, if dashed { MUTED() } else { ACCENT });
    if dashed {
        painter.extend(Shape::dashed_line(&line, stroke, 4.0, 3.0));
    } else {
        painter.add(Shape::line(line, stroke));
    }
}

/// The part of the segment p-q inside the rectangle, if any (Liang-Barsky).
fn clip(r: Rect, p: Pos2, q: Pos2) -> Option<(Pos2, Pos2)> {
    let d = q - p;
    let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
    for (dir, to_edge) in [(-d.x, p.x - r.left()), (d.x, r.right() - p.x), (-d.y, p.y - r.top()), (d.y, r.bottom() - p.y)] {
        if dir.abs() < 1e-9 {
            if to_edge < 0.0 {
                return None;
            }
        } else {
            let t = to_edge / dir;
            if dir < 0.0 {
                lo = lo.max(t);
            } else {
                hi = hi.min(t);
            }
        }
    }
    (lo < hi).then(|| (p + d * lo, p + d * hi))
}

/// The ramp of a pocket from the side: straight down at the start, or sloping over the distance
/// typed, for the depth of one pass.
pub(super) fn ramp_straight_diagram(ui: &mut Ui, op: &Op, unit: &str) {
    let Some((painter, r)) = diagram_box(ui) else { return };
    let depth = if op.tool.pass_depth > 0.0 { op.tool.pass_depth } else { 1.0 };
    let length = op.ramp_distance.max(1e-6);
    let (top, bottom) = (r.top() + 14.0, r.bottom() - 6.0);
    let y = |z: f64| top + (z / depth) as f32 * (bottom - top);
    painter.line_segment([pos2(r.left(), top), pos2(r.right(), top)], Stroke::new(1.0, MUTED()));
    painter.text(pos2(r.left(), top - 2.0), Align2::LEFT_BOTTOM, tr("Top of the board"), FontId::proportional(10.5), MUTED());
    let font = FontId::proportional(11.0);
    if op.ramp {
        let end = r.left() + (length / (length * 2.0)) as f32 * r.width();
        painter.add(Shape::line(vec![pos2(r.left(), y(0.0)), pos2(end, y(depth)), pos2(r.right(), y(depth))], Stroke::new(2.0, ACCENT)));
        painter.text(
            pos2(end + 6.0, y(depth / 2.0)),
            Align2::LEFT_CENTER,
            format!("{} {unit}", toolpath::trim(round3(length))),
            font,
            TEXT(),
        );
    } else {
        let at = r.left() + r.width() * 0.3;
        painter.add(Shape::line(vec![pos2(at, top), pos2(at, y(depth)), pos2(r.right(), y(depth))], Stroke::new(2.0, ACCENT)));
        painter.text(pos2(at + 6.0, y(depth / 2.0)), Align2::LEFT_CENTER, tr("plunges straight down"), font, TEXT());
    }
    painter.text(
        pos2(r.right(), y(depth) + 3.0),
        Align2::RIGHT_TOP,
        tf!("one pass: {} {}", toolpath::trim(round3(depth)), unit),
        FontId::proportional(10.5),
        MUTED(),
    );
}
