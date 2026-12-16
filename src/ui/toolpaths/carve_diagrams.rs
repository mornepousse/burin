//! Small drawings in the forms of the V-carve, texture, moulding, flute, thread and chamfer: each
//! shows what its numbers do, as they are typed, and is there with its checkbox unticked too.

use crate::cam::toolpath::{self, FluteEnds, Op};
use crate::i18n::tr;
use crate::ui::theme::{self, ACCENT, MUTED, TEXT};
use crate::ui::toolpaths::profile_diagrams::diagram_box;
use egui::{pos2, vec2, Align2, FontId, Painter, Pos2, Rect, Stroke, Ui};

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

fn n(v: f64) -> String {
    format!("{}", round3(v))
}

/// A caption in the drawing, small.
fn say(painter: &Painter, at: Pos2, align: Align2, text: impl AsRef<str>, strong: bool) {
    let (size, color) = if strong { (11.0, TEXT()) } else { (10.5, MUTED()) };
    painter.text(at, align, text.as_ref(), FontId::proportional(size), color);
}

/// The part of a line through `p` along `d` that lies inside `r`, if any.
fn clip_line(r: Rect, p: Pos2, d: egui::Vec2) -> Option<[Pos2; 2]> {
    let (mut lo, mut hi) = (f32::NEG_INFINITY, f32::INFINITY);
    for (o, dir, min, max) in [(p.x, d.x, r.left(), r.right()), (p.y, d.y, r.top(), r.bottom())] {
        if dir.abs() < 1e-6 {
            if o < min || o > max {
                return None;
            }
            continue;
        }
        let (a, b) = ((min - o) / dir, (max - o) / dir);
        lo = lo.max(a.min(b));
        hi = hi.min(a.max(b));
    }
    (lo < hi).then(|| [p + d * lo, p + d * hi])
}

/// Parallel rows across `r` at an angle (anticlockwise from the right), `spacing` apart.
fn rows_at(r: Rect, angle: f64, spacing: f32) -> Vec<[Pos2; 2]> {
    let a = angle.to_radians() as f32;
    let (d, normal) = (vec2(a.cos(), -a.sin()), vec2(a.sin(), a.cos()));
    let count = (r.size().length() / spacing / 2.0) as i32 + 1;
    (-count..=count).filter_map(|k| clip_line(r, r.center() + normal * (k as f32 * spacing), d)).collect()
}

/// The flats of a V-carve cleared from above: rings that follow the edge, or rows at an angle.
pub(super) fn flats_diagram(ui: &mut Ui, op: &Op) {
    let Some((painter, r)) = diagram_box(ui) else { return };
    let flat = Rect::from_center_size(r.center() + vec2(0.0, -4.0), vec2(r.width() * 0.7, r.height() - 16.0));
    painter.rect_stroke(flat, 4.0, Stroke::new(1.5, theme::CUT), egui::StrokeKind::Middle);
    let inner = flat.shrink(2.0);
    if op.raster {
        for [a, b] in rows_at(inner, op.raster_angle, 7.0) {
            painter.line_segment([a, b], Stroke::new(1.5, ACCENT));
        }
        say(&painter, pos2(r.left(), r.bottom()), Align2::LEFT_BOTTOM, tf!("rows at {}°", n(op.raster_angle)), true);
    } else {
        let mut ring = flat.shrink(6.0);
        while ring.width() > 4.0 && ring.height() > 4.0 {
            painter.rect_stroke(ring, 2.0, Stroke::new(1.5, ACCENT), egui::StrokeKind::Middle);
            ring = ring.shrink(6.0);
        }
        say(&painter, pos2(r.left(), r.bottom()), Align2::LEFT_BOTTOM, tr("rings, from the edge inwards"), true);
    }
}

/// What "clear the whole flat" changes: one ring a radius inside the edge, or rings to the middle.
pub(super) fn whole_flat_diagram(ui: &mut Ui, op: &Op) {
    let Some((painter, r)) = diagram_box(ui) else { return };
    let flat = Rect::from_center_size(r.center() + vec2(0.0, -4.0), vec2(r.width() * 0.7, r.height() - 16.0));
    painter.rect_stroke(flat, 4.0, Stroke::new(1.5, theme::CUT), egui::StrokeKind::Middle);
    let mut ring = flat.shrink(6.0);
    painter.rect_stroke(ring, 2.0, Stroke::new(1.5, ACCENT), egui::StrokeKind::Middle);
    if op.clear_flat {
        loop {
            ring = ring.shrink(6.0);
            if ring.width() < 4.0 || ring.height() < 4.0 {
                break;
            }
            painter.rect_stroke(ring, 2.0, Stroke::new(1.5, ACCENT), egui::StrokeKind::Middle);
        }
    }
    let says = if op.clear_flat { tr("rings until nothing is left") } else { tr("one ring, a radius inside the edge") };
    say(&painter, pos2(r.left(), r.bottom()), Align2::LEFT_BOTTOM, says, true);
}

/// The texture from above: short marks in rows at the angle, as long as the lengths say; the
/// numbers beside them.
pub(super) fn texture_diagram(ui: &mut Ui, op: &Op, unit: &str) {
    let Some((painter, r)) = diagram_box(ui) else { return };
    let area = Rect::from_min_max(r.min + vec2(0.0, 13.0), r.max - vec2(0.0, 26.0));
    painter.rect_stroke(area, 3.0, Stroke::new(1.0, MUTED()), egui::StrokeKind::Middle);
    let area_painter = painter.with_clip_rect(area);
    let (len_lo, len_hi) = (op.tex_length[0].min(op.tex_length[1]), op.tex_length[0].max(op.tex_length[1]).max(1e-6));
    // The longest mark is about a third of the width; the shortest keeps its share of it.
    let long = area.width() / 4.0;
    let short = (long * (len_lo / len_hi) as f32).clamp(4.0, long);
    let a = op.raster_angle.to_radians() as f32;
    let d = vec2(a.cos(), -a.sin());
    for (row, [from, to]) in rows_at(area.shrink(1.0), op.raster_angle, 6.0).into_iter().enumerate() {
        let length = (to - from).length();
        // Marks of two lengths in turn, each starting before the last one ends by the overlap.
        let mut u = (row as f32 * 7.0) % 9.0;
        let mut k = row;
        while u < length {
            let mark = if k % 2 == 0 { long } else { short };
            // Neighbouring marks sit a little to either side, so where they overlap it shows.
            let aside = vec2(a.sin(), a.cos()) * if k % 2 == 0 { -1.5 } else { 1.5 };
            area_painter.line_segment([from + aside + d * u, from + aside + d * (u + mark)], Stroke::new(1.5, ACCENT));
            u += mark * (1.0 - op.tex_variation as f32).max(0.1) + 3.0;
            k += 1;
        }
    }
    let (cut_lo, cut_hi) = (op.tex_cut[0].min(op.tex_cut[1]), op.tex_cut[0].max(op.tex_cut[1]));
    say(
        &painter,
        pos2(r.left(), r.top() - 1.0),
        Align2::LEFT_TOP,
        tf!("{}° · rows {} {unit} apart", n(op.raster_angle), n(op.stepover)),
        false,
    );
    say(&painter, pos2(r.left(), r.bottom() - 12.0), Align2::LEFT_BOTTOM, tf!("marks {}-{} {unit} long", n(len_lo), n(len_hi)), false);
    say(&painter, pos2(r.left(), r.bottom() + 1.0), Align2::LEFT_BOTTOM, tf!("cut {}-{} {unit} deep", n(cut_lo), n(cut_hi)), false);
}

/// The moulding across the rail: the profile, the tool above it by the gap, and its passes
/// side by side a stepover apart (the tool's width as the measure).
pub(super) fn moulding_diagram(ui: &mut Ui, op: &Op, unit: &str) {
    let Some((painter, r)) = diagram_box(ui) else { return };
    let tool_px = 22.0;
    let per_dia = |v: f64| (tool_px * v / op.tool.dia.max(1e-6)) as f32;
    let (step, gap) = (per_dia(op.stepover).clamp(5.0, 60.0), per_dia(op.gap).clamp(2.0, 14.0));
    let base = r.bottom() - 18.0;
    // A rounded profile, high at the left and falling to the right.
    let height = |x: f32| 6.0 + 14.0 * (1.0 - (x / r.width()).clamp(0.0, 1.0).powi(2));
    let surface: Vec<Pos2> =
        (0..=24).map(|i| pos2(r.left() + r.width() * i as f32 / 24.0, base - height(r.width() * i as f32 / 24.0))).collect();
    // The wood below the profile, hatched (a filled polygon would need to be convex).
    for p in surface.iter().step_by(2) {
        painter.line_segment([*p, pos2(p.x, base + 4.0)], Stroke::new(1.0, theme::SHEET_INK.gamma_multiply(0.25)));
    }
    painter.add(egui::Shape::line(surface, Stroke::new(2.0, theme::CUT)));
    // The tool's passes: a tip above the surface by the gap, one every stepover.
    let mut x = r.left() + step / 2.0;
    let mut first = true;
    while x < r.right() {
        let tip = pos2(x, base - height(x - r.left()) - gap);
        painter.circle_stroke(tip, 2.5, Stroke::new(1.5, ACCENT));
        if first {
            painter.line_segment([tip, tip + vec2(0.0, gap)], Stroke::new(1.0, MUTED()));
            first = false;
        }
        x += step;
    }
    say(&painter, pos2(r.left(), r.top() - 2.0), Align2::LEFT_TOP, tf!("{} {unit} above the profile", n(op.gap)), false);
    say(&painter, pos2(r.left(), r.bottom() + 1.0), Align2::LEFT_BOTTOM, tf!("a pass every {} {unit}", n(op.stepover)), false);
}

/// The groove of a flute along its line, from the side: it goes down along the ramp at the
/// chosen end or ends, then runs level.
pub(super) fn flute_diagram(ui: &mut Ui, op: &Op) {
    let Some((painter, r)) = diagram_box(ui) else { return };
    let (top, bottom) = (r.top() + 14.0, r.bottom() - 16.0);
    painter.line_segment([pos2(r.left(), top), pos2(r.right(), top)], Stroke::new(1.0, MUTED()));
    say(&painter, pos2(r.left(), top - 2.0), Align2::LEFT_BOTTOM, tr("Top of the board"), false);
    let share = (op.flute_ramp / 100.0).clamp(0.01, 1.0) as f32;
    let (start, end) = match op.flute_ends {
        FluteEnds::Both => (share / 2.0, share / 2.0),
        FluteEnds::Start => (share, 0.0),
        FluteEnds::End => (0.0, share),
    };
    let x = |f: f32| r.left() + f * r.width();
    // A ramp that has no length is a plunge straight down.
    let route = vec![pos2(x(0.0), top), pos2(x(start), bottom), pos2(x(1.0 - end), bottom), pos2(x(1.0), top)];
    painter.add(egui::Shape::line(route, Stroke::new(2.0, ACCENT)));
    let says = tf!("ramp: {}% of the line", format!("{:.0}", op.flute_ramp));
    say(&painter, pos2(r.center().x, bottom + 4.0), Align2::CENTER_TOP, says, true);
}

/// A thread from the side: the wall with its teeth, how deep they go and the passes that share
/// that depth; the pitch, depth and passes written beside it.
pub(super) fn thread_diagram(ui: &mut Ui, op: &Op, unit: &str) {
    let Some((painter, r)) = diagram_box(ui) else { return };
    let pitch_px = 14.0;
    let depth = toolpath::thread_depth(op).max(0.0);
    let depth_px = (pitch_px * (depth / op.thread_pitch.max(1e-6)) as f32).clamp(4.0, 26.0);
    // The picture takes the right of the box; the numbers the left.
    let axis = r.right() - 66.0;
    // In a hole the teeth point away from the axis, round a post towards it.
    let side = if op.thread_inside { 1.0 } else { -1.0 };
    let crest = axis + 10.0 + if op.thread_inside { 0.0 } else { depth_px };
    let slant = if op.thread_left { -1.0 } else { 1.0 };
    let (top, mut y) = (r.top() + 2.0, r.top() + 2.0);
    let mut route = vec![pos2(crest, y)];
    while y + pitch_px < r.bottom() - 2.0 {
        route.push(pos2(crest + side * depth_px, y + pitch_px * (0.5 - 0.2 * slant)));
        route.push(pos2(crest, y + pitch_px));
        y += pitch_px;
    }
    painter.add(egui::Shape::line(route, Stroke::new(2.0, theme::CUT)));
    painter.line_segment([pos2(axis, top), pos2(axis, y)], Stroke::new(1.0, MUTED()));
    let what = if op.thread_inside { tr("hole") } else { tr("post") };
    say(&painter, pos2(axis - 3.0, top + 6.0), Align2::RIGHT_CENTER, what, false);
    // The passes: a dashed line at each share of the depth.
    let passes = op.thread_passes.clamp(1, 8);
    for k in 1..=passes {
        let x = crest + side * depth_px * k as f32 / passes as f32;
        painter.add(egui::Shape::dashed_line(&[pos2(x, top), pos2(x, y)], Stroke::new(1.0, ACCENT), 3.0, 3.0));
    }
    say(&painter, pos2(r.left(), r.top() + 6.0), Align2::LEFT_CENTER, tf!("pitch {} {unit}", n(op.thread_pitch)), true);
    say(&painter, pos2(r.left(), r.top() + 24.0), Align2::LEFT_CENTER, tf!("deep {} {unit}", n(depth)), false);
    say(
        &painter,
        pos2(r.left(), r.top() + 40.0),
        Align2::LEFT_CENTER,
        tn!(op.thread_passes.max(1), "{} pass", "{} passes", op.thread_passes.max(1)),
        false,
    );
}

/// A chamfer across the edge of the board: the bevel, as wide and as deep as the numbers say.
pub(super) fn chamfer_diagram(ui: &mut Ui, op: &Op, unit: &str) {
    let Some((painter, r)) = diagram_box(ui) else { return };
    let depth = toolpath::chamfer_depth(op);
    let width = op.chamfer_width.max(0.0);
    let scale = if width.max(depth) > 0.0 { (26.0 / width.max(depth)) as f32 } else { 1.0 };
    let (w, d) = ((width as f32 * scale).clamp(3.0, 30.0), (depth as f32 * scale).clamp(3.0, 30.0));
    let (left, top) = (r.left() + 4.0, r.top() + 8.0);
    let edge = left + 100.0;
    let floor = top + 34.0;
    let board = vec![pos2(left, floor), pos2(left, top), pos2(edge - w, top), pos2(edge, top + d), pos2(edge, floor)];
    painter.add(egui::Shape::line(board, Stroke::new(2.0, theme::CUT)));
    painter.line_segment([pos2(edge - w, top - 4.0), pos2(edge, top - 4.0)], Stroke::new(1.5, ACCENT));
    painter.line_segment([pos2(edge + 6.0, top), pos2(edge + 6.0, top + d)], Stroke::new(1.5, ACCENT));
    say(&painter, pos2(r.left(), r.bottom() - 12.0), Align2::LEFT_BOTTOM, tf!("wide {} {unit}", n(width)), true);
    say(&painter, pos2(r.left(), r.bottom() + 1.0), Align2::LEFT_BOTTOM, tf!("deep {} {unit}", n(depth)), true);
}

/// The V-bit's groove across the board: the sides at the bit's angle, ending in a point, or
/// stopped at the flat bottom when there is one.
pub(super) fn vcarve_diagram(ui: &mut Ui, op: &Op, unit: &str) {
    let Some((painter, r)) = diagram_box(ui) else { return };
    let angle = op.tool.angle.clamp(20.0, 150.0).to_radians() / 2.0;
    let half = (angle.tan() as f32).min(1.6);
    let (top, full) = (r.top() + 6.0, 26.0);
    // A groove as wide as the bit is across is as deep as `full` points; the flat depth keeps its share.
    let real_full = (op.tool.dia / 2.0 / angle.tan()).max(1e-6);
    let flat = op.flat_depth > 0.0;
    let deep = if flat { ((op.flat_depth / real_full) as f32 * full).clamp(4.0, full) } else { full };
    let floor_half = if flat { 12.0 } else { 0.0 };
    let x = r.left() + 56.0;
    painter.line_segment([pos2(r.left(), top), pos2(x + 56.0, top)], Stroke::new(1.0, MUTED()));
    let route = vec![
        pos2(x - floor_half - deep * half, top),
        pos2(x - floor_half, top + deep),
        pos2(x + floor_half, top + deep),
        pos2(x + floor_half + deep * half, top),
    ];
    painter.add(egui::Shape::line(route, Stroke::new(2.0, theme::CUT)));
    painter.circle_filled(pos2(x, top + deep), 3.0, ACCENT);
    say(&painter, pos2(r.right(), r.top()), Align2::RIGHT_TOP, tf!("V-bit {}°", n(op.tool.angle)), true);
    let says = if flat { tf!("flat bottom at {} {unit}", n(op.flat_depth)) } else { tr("a point, deeper where wider").to_string() };
    say(&painter, pos2(r.left(), r.bottom()), Align2::LEFT_BOTTOM, says, false);
}
