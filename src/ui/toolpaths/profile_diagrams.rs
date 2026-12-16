//! Small drawings in the profile form that follow its values: the ramp seen from the side, the
//! way in and out seen from above. What each setting does shows as it is typed.

use crate::cam::toolpath::{self, Op, RampKind, Side, StartAt};
use crate::i18n::tr;
use crate::ui::theme::{self, ACCENT, CARD, MUTED, TEXT};
use egui::{pos2, vec2, Align2, FontId, Pos2, Rect, Sense, Stroke, Ui};

/// The drawings' size on screen, in points.
const DIAGRAM_SIZE: egui::Vec2 = vec2(230.0, 92.0);

/// The room kept around a drawing inside its box, in points.
const DIAGRAM_MARGIN: f32 = 12.0;

/// The ramp from the side: the top of the board, the depth of one pass, and the way down.
pub(super) fn ramp_diagram(ui: &mut Ui, op: &Op, unit: &str) {
    let Some((painter, r)) = diagram_box(ui) else { return };
    let depth = if op.tool.pass_depth > 0.0 { op.tool.pass_depth } else { 1.0 };
    let length = ramp_length(op, depth);
    let spiral = op.ramp_kind == RampKind::Spiral;
    // Across: the ramp and as much again of the cut after it; down: one pass, drawn deep enough to see.
    let x = |d: f64| r.left() + (d / (length * 2.0).max(1e-9)) as f32 * r.width();
    let (top, bottom) = (r.top() + 14.0, r.bottom() - 6.0);
    let y = |z: f64| top + (z / depth) as f32 * (bottom - top);
    painter.line_segment([pos2(r.left(), top), pos2(r.right(), top)], Stroke::new(1.0, MUTED()));
    painter.text(pos2(r.left(), top - 2.0), Align2::LEFT_BOTTOM, tr("Top of the board"), FontId::proportional(10.5), MUTED());
    if !op.ramp {
        // No ramp: straight down at the start, then along the cut.
        let at = r.left() + r.width() * 0.3;
        painter.add(egui::Shape::line(vec![pos2(at, top), pos2(at, y(depth)), pos2(r.right(), y(depth))], Stroke::new(2.0, ACCENT)));
        painter.text(pos2(at + 6.0, y(depth / 2.0)), Align2::LEFT_CENTER, tr("plunges straight down"), FontId::proportional(11.0), TEXT());
        painter.text(
            pos2(r.right(), y(depth) + 3.0),
            Align2::RIGHT_TOP,
            tf!("one pass: {} {}", toolpath::trim(round3(depth)), unit),
            FontId::proportional(10.5),
            MUTED(),
        );
        return;
    }
    let route: Vec<Pos2> = match op.ramp_kind {
        RampKind::ZigZag => vec![pos2(x(0.0), y(0.0)), pos2(x(length), y(depth / 2.0)), pos2(x(0.0), y(depth)), pos2(r.right(), y(depth))],
        _ => vec![pos2(x(0.0), y(0.0)), pos2(x(length), y(depth)), pos2(r.right(), y(depth))],
    };
    painter.add(egui::Shape::line(route, Stroke::new(2.0, ACCENT)));
    let says = if spiral {
        tr("all the way round").to_string()
    } else if op.ramp_by_angle {
        format!("{}°  ({} {unit})", toolpath::trim(op.ramp_angle), toolpath::trim(round3(length)))
    } else {
        format!("{} {unit}", toolpath::trim(round3(length)))
    };
    painter.text(pos2(x(length) + 6.0, y(depth / 2.0)), Align2::LEFT_CENTER, says, FontId::proportional(11.0), TEXT());
    painter.text(
        pos2(r.right(), y(depth) + 3.0),
        Align2::RIGHT_TOP,
        tf!("one pass: {} {}", toolpath::trim(round3(depth)), unit),
        FontId::proportional(10.5),
        MUTED(),
    );
}

/// How long the ramp is along the cut: typed, or worked out from its angle and kept to its
/// longest; for a spiral, drawn as the whole shape.
fn ramp_length(op: &Op, depth: f64) -> f64 {
    if op.ramp_kind == RampKind::Spiral {
        return depth * 20.0;
    }
    if op.ramp_by_angle {
        let a = op.ramp_angle.clamp(0.5, 89.5).to_radians();
        let l = depth / a.tan();
        if op.ramp_angle_limit > 0.0 {
            l.min(op.ramp_angle_limit)
        } else {
            l
        }
    } else {
        op.ramp_distance.max(1e-6)
    }
}

/// The way in (and out) from above: the edge being cut, the waste side above it, the lead
/// coming down to the edge, the overcut past the start, and the lead out.
pub(super) fn lead_diagram(ui: &mut Ui, op: &Op, unit: &str) {
    let Some((painter, r)) = diagram_box(ui) else { return };
    let lead = lead_points(op);
    let reach = lead.iter().fold(op.overcut.max(0.0), |m, p| m.max(p[0].abs()).max(p[1].abs())).max(1e-6);
    // The start of the cut in the middle, the lead to the left, room for the overcut and lead out.
    let scale = (r.width() * 0.42).min(r.height() - 30.0) / reach as f32;
    let start = pos2(r.center().x, r.bottom() - 18.0);
    let at = |p: [f64; 2]| start + vec2(p[0] as f32 * scale, -p[1] as f32 * scale);
    painter.rect_filled(
        Rect::from_min_max(pos2(r.left(), start.y), pos2(r.right(), r.bottom() + 4.0)),
        2.0,
        theme::SHEET_INK.gamma_multiply(0.25),
    );
    painter.line_segment([pos2(r.left(), start.y), pos2(r.right(), start.y)], Stroke::new(2.0, theme::CUT));
    painter.text(pos2(r.right(), r.top()), Align2::RIGHT_TOP, tr("waste side"), FontId::proportional(10.5), MUTED());
    painter.text(pos2(r.right(), start.y + 2.0), Align2::RIGHT_TOP, tr("part"), FontId::proportional(10.5), MUTED());
    if !op.lead {
        // No lead: down onto the line itself, where the cut starts.
        painter.circle_stroke(start, 6.0, Stroke::new(2.0, ACCENT));
        painter.circle_filled(start, 3.0, TEXT());
        painter.text(
            pos2(r.left(), start.y + 3.0),
            Align2::LEFT_TOP,
            tr("goes down right on the line"),
            FontId::proportional(11.0),
            TEXT(),
        );
        return;
    }
    let pts: Vec<Pos2> = lead.iter().map(|p| at(*p)).collect();
    painter.add(egui::Shape::line(pts.clone(), Stroke::new(2.0, ACCENT)));
    if op.overcut > 0.0 {
        painter.line_segment([start, at([op.overcut, 0.0])], Stroke::new(4.0, ACCENT.gamma_multiply(0.6)));
    }
    if op.lead_out {
        // Out the same way, from where the overcut ends.
        let shift = [op.overcut.max(0.0), 0.0];
        let out: Vec<Pos2> = lead.iter().rev().map(|p| at([shift[0] - p[0], p[1]])).collect();
        painter.add(egui::Shape::dashed_line(&out, Stroke::new(1.5, ACCENT), 4.0, 3.0));
    }
    painter.circle_filled(start, 3.0, TEXT());
    painter.text(pos2(r.left(), start.y + 3.0), Align2::LEFT_TOP, lead_words(op, unit), FontId::proportional(11.0), TEXT());
}

/// The lead's points in the drawing's plane, ending at the start of the cut (0, 0), the waste
/// side up and the cut running right.
fn lead_points(op: &Op) -> Vec<[f64; 2]> {
    let length = op.lead_length().max(0.0);
    if op.lead_circular && op.lead_radius > 0.0 {
        let r = op.lead_radius;
        let sweep = if op.lead_by_angle { op.lead_sweep.to_radians() } else { (length / r).min(std::f64::consts::FRAC_PI_2) };
        (0..=16).map(|i| sweep * (16 - i) as f64 / 16.0).map(|f| [-r * f.sin(), r - r * f.cos()]).collect()
    } else {
        let a = op.lead_angle.clamp(0.0, 180.0).to_radians();
        vec![[-length * a.cos(), length * a.sin()], [0.0, 0.0]]
    }
}

/// The lead's values written beside it.
fn lead_words(op: &Op, unit: &str) -> String {
    let n = |v: f64| toolpath::trim(round3(v));
    if op.lead_circular {
        format!("R {} {unit}  ·  {} {unit}", n(op.lead_radius), n(op.lead_length()))
    } else {
        format!("{}°  ·  {} {unit}", n(op.lead_angle), n(op.lead_distance))
    }
}

/// Where the little shapes of the order drawing are, in the order they were drawn, on a square
/// of side 1 with the tool's start at its bottom left.
pub(super) const ORDER_SPOTS: [[f64; 2]; 5] = [[0.8, 0.25], [0.2, 0.75], [0.5, 0.5], [0.22, 0.22], [0.8, 0.78]];

/// The order the shapes are cut in: a few shapes, numbered as the ticked ways would cut them
/// (worked out as the cut is), the travel between them dashed from the tool's start.
pub(super) fn order_diagram(ui: &mut Ui, op: &Op) {
    let Some((painter, r)) = diagram_box(ui) else { return };
    let half = 0.07;
    let shapes: Vec<(Vec<[f64; 2]>, bool)> = ORDER_SPOTS
        .iter()
        .map(|c| {
            (vec![[c[0] - half, c[1] - half], [c[0] + half, c[1] - half], [c[0] + half, c[1] + half], [c[0] - half, c[1] + half]], true)
        })
        .collect();
    let order = toolpath::order_of_shapes(&shapes, op.order_choices.unwrap_or_default(), [0.0, 0.0, 0.0]);
    let at = unit_square(r);
    for (pts, _) in &shapes {
        let mut ring: Vec<Pos2> = pts.iter().map(|p| at(*p)).collect();
        ring.push(ring[0]);
        painter.add(egui::Shape::line(ring, Stroke::new(1.2, MUTED())));
    }
    let mut travel = vec![at([0.0, 0.0])];
    travel.extend(order.iter().map(|i| at(ORDER_SPOTS[*i])));
    painter.add(egui::Shape::dashed_line(&travel, Stroke::new(1.2, ACCENT), 4.0, 3.0));
    painter.circle_filled(at([0.0, 0.0]), 3.0, ACCENT);
    for (n, i) in order.iter().enumerate() {
        painter.text(at(ORDER_SPOTS[*i]), Align2::CENTER_CENTER, (n + 1).to_string(), FontId::proportional(11.0), TEXT());
    }
}

/// Where a shape starts and which way round it is cut: a rectangle, its start, the way the tool
/// goes on from it, and for "nearest" where the tool comes from.
pub(super) fn start_diagram(ui: &mut Ui, op: &Op) {
    let Some((painter, r)) = diagram_box(ui) else { return };
    let at = unit_square(r);
    let (lo, hi) = ([0.2, 0.15], [0.8, 0.85]);
    let corners = [lo, [hi[0], lo[1]], hi, [lo[0], hi[1]]];
    let mut ring: Vec<Pos2> = corners.iter().map(|p| at(*p)).collect();
    ring.push(ring[0]);
    painter.add(egui::Shape::line(ring, Stroke::new(1.5, TEXT())));
    let (mx, my) = ((lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0);
    // The picker's eight spots: top left, top middle, top right, right middle, and on round.
    let spots = [[lo[0], hi[1]], [mx, hi[1]], hi, [hi[0], my], [hi[0], lo[1]], [mx, lo[1]], lo, [lo[0], my]];
    let start = match op.start_at {
        StartAt::Keep => lo,
        StartAt::Optimize => {
            let tool = [0.95, 0.98];
            painter.circle_stroke(at(tool), 4.0, Stroke::new(1.2, MUTED()));
            painter.add(egui::Shape::dashed_line(&[at(tool), at(hi)], Stroke::new(1.0, MUTED()), 3.0, 3.0));
            hi
        }
        StartAt::Near(i) => spots[usize::from(i).min(7)],
    };
    // An outside cut goes anticlockwise unless it climbs; an inside one the other way.
    let anticlockwise = if op.side == Side::Inside { op.climb } else { !op.climb };
    let way = round_the_box(start, lo, hi, anticlockwise);
    let tip = [start[0] + way[0] * 0.28, start[1] + way[1] * 0.28];
    painter.arrow(at(start), at(tip) - at(start), Stroke::new(2.0, ACCENT));
    painter.circle_filled(at(start), 4.0, ACCENT);
    let says = if op.climb { tr("Climb") } else { tr("Conventional") };
    painter.text(pos2(r.right(), r.bottom()), Align2::RIGHT_BOTTOM, says, FontId::proportional(10.5), MUTED());
}

/// The way along a box's edge from a point on it, going round it anticlockwise or not.
fn round_the_box(p: [f64; 2], lo: [f64; 2], hi: [f64; 2], anticlockwise: bool) -> [f64; 2] {
    let on = |a: f64, b: f64| (a - b).abs() < 1e-9;
    let way = if on(p[1], lo[1]) && !on(p[0], hi[0]) {
        [1.0, 0.0]
    } else if on(p[0], hi[0]) && !on(p[1], hi[1]) {
        [0.0, 1.0]
    } else if on(p[1], hi[1]) && !on(p[0], lo[0]) {
        [-1.0, 0.0]
    } else {
        [0.0, -1.0]
    };
    if anticlockwise {
        way
    } else {
        // Clockwise: the way into this point, reversed.
        let back = round_the_box_before(p, lo, hi);
        [-back[0], -back[1]]
    }
}

/// The anticlockwise way along the edge that arrives at a point.
fn round_the_box_before(p: [f64; 2], lo: [f64; 2], hi: [f64; 2]) -> [f64; 2] {
    let on = |a: f64, b: f64| (a - b).abs() < 1e-9;
    if on(p[1], lo[1]) && !on(p[0], lo[0]) {
        [1.0, 0.0]
    } else if on(p[0], hi[0]) && !on(p[1], lo[1]) {
        [0.0, 1.0]
    } else if on(p[1], hi[1]) && !on(p[0], hi[0]) {
        [-1.0, 0.0]
    } else {
        [0.0, -1.0]
    }
}

/// An outside corner from above: the part in the corner, and the tool's centre going round it,
/// in an arc or straight into the corner and out.
pub(super) fn corners_diagram(ui: &mut Ui, op: &Op) {
    let Some((painter, r)) = diagram_box(ui) else { return };
    let at = unit_square(r);
    let (c, tool) = ([0.5, 0.5], 0.16);
    painter.add(egui::Shape::convex_polygon(
        vec![at([0.0, 0.0]), at([c[0], 0.0]), at(c), at([0.0, c[1]])],
        theme::SHEET_INK.gamma_multiply(0.25),
        Stroke::NONE,
    ));
    painter.add(egui::Shape::line(vec![at([0.0, c[1]]), at(c), at([c[0], 0.0])], Stroke::new(2.0, theme::CUT)));
    painter.text(at([0.05, 0.08]), Align2::LEFT_BOTTOM, tr("part"), FontId::proportional(10.5), MUTED());
    let mut route = vec![at([0.0, c[1] + tool])];
    let corner = if op.sharp_corners && op.side == Side::Outside {
        route.push(at([c[0] + tool, c[1] + tool]));
        [c[0] + tool, c[1] + tool]
    } else {
        route.extend((0..=12).map(|k| {
            let a = std::f64::consts::FRAC_PI_2 * (1.0 - k as f64 / 12.0);
            at([c[0] + tool * a.cos(), c[1] + tool * a.sin()])
        }));
        [c[0] + tool * 0.707, c[1] + tool * 0.707]
    };
    route.push(at([c[0] + tool, 0.0]));
    painter.add(egui::Shape::line(route, Stroke::new(2.0, ACCENT)));
    let scale = at([1.0, 0.0]).x - at([0.0, 0.0]).x;
    painter.add(egui::Shape::dashed_line(&circle_points(at(corner), tool as f32 * scale), Stroke::new(1.0, MUTED()), 3.0, 3.0));
}

/// Points round a circle on the screen, closed.
fn circle_points(c: Pos2, r: f32) -> Vec<Pos2> {
    (0..=32)
        .map(|k| c + vec2(r * (k as f32 / 32.0 * std::f32::consts::TAU).cos(), r * (k as f32 / 32.0 * std::f32::consts::TAU).sin()))
        .collect()
}

/// From a square of side 1 (y up) to the middle of a drawing's room, as large as it fits.
pub(super) fn unit_square(r: Rect) -> impl Fn([f64; 2]) -> Pos2 {
    let side = r.width().min(r.height());
    let corner = pos2(r.center().x - side / 2.0, r.center().y + side / 2.0);
    move |p: [f64; 2]| corner + vec2(p[0] as f32 * side, -p[1] as f32 * side)
}

/// A box for a drawing, the room inside it to draw in; none when the form is too narrow.
pub(in crate::ui::toolpaths) fn diagram_box(ui: &mut Ui) -> Option<(egui::Painter, Rect)> {
    let width = DIAGRAM_SIZE.x.min(ui.available_width());
    if width < 120.0 {
        return None;
    }
    let (rect, _) = ui.allocate_exact_size(vec2(width, DIAGRAM_SIZE.y), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 8.0, CARD());
    Some((painter, rect.shrink(DIAGRAM_MARGIN)))
}

pub(super) fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}
