//! Small drawings in the 3D roughing and finishing forms that follow their values: where the
//! cutting is kept to, how the model is roughed (levels or rows), and how it is finished.

use crate::cam::toolpath::{self, Boundary, Op};
use crate::i18n::tr;
use crate::ui::theme::{self, ACCENT, MUTED, TEXT};
use crate::ui::toolpaths::profile_diagrams::diagram_box;
use egui::{pos2, vec2, Align2, FontId, Pos2, Rect, Shape, Stroke, Ui};

/// The material from above, the model on it, and the line the cutting is kept inside.
pub(super) fn boundary_diagram(ui: &mut Ui, op: &Op, unit: &str) {
    let Some((painter, r)) = diagram_box(ui) else { return };
    // The model on the left, the words on the right, clear of it.
    let (centre, rx, ry) = (pos2(r.left() + 42.0, r.center().y + 8.0), 28.0, 14.0);
    painter.rect_filled(r, 2.0, theme::SHEET_INK.gamma_multiply(0.25));
    let ring = |grow: f32| -> Vec<Pos2> {
        (0..=40)
            .map(|k| {
                let a = k as f32 / 40.0 * std::f32::consts::TAU;
                centre + vec2((rx + grow) * a.cos(), (ry + grow) * a.sin())
            })
            .collect()
    };
    painter.add(Shape::line(ring(0.0), Stroke::new(3.0, MUTED())));
    // The gap is for show, not to scale: the typed offset is written beside it.
    let gap = (op.boundary_offset as f32 * 2.0).clamp(-5.0, 9.0);
    let says = match op.boundary {
        Boundary::Model => {
            painter.add(Shape::dashed_line(&ring(gap), Stroke::new(2.0, ACCENT), 5.0, 3.0));
            tr("kept to the model's outline")
        }
        Boundary::Material => {
            let edge = r.shrink(2.0 - gap.min(0.0));
            painter.add(Shape::closed_line(
                vec![edge.left_top(), edge.right_top(), edge.right_bottom(), edge.left_bottom()],
                Stroke::new(2.0, ACCENT),
            ));
            tr("all the material")
        }
        Boundary::Selected => {
            let chosen: Vec<Pos2> = [[-0.25, -0.2], [0.35, -0.3], [0.45, 0.25], [-0.3, 0.3]]
                .iter()
                .map(|p| centre + vec2(p[0] * 2.0 * rx, p[1] * 2.0 * ry * 1.4))
                .collect();
            painter.add(Shape::closed_line(chosen, Stroke::new(2.0, ACCENT)));
            tr("inside the vectors you picked")
        }
    };
    painter.text(pos2(r.right() - 4.0, r.top() + 2.0), Align2::RIGHT_TOP, says, FontId::proportional(10.5), TEXT());
    painter.text(pos2(r.right() - 4.0, r.bottom() - 2.0), Align2::RIGHT_BOTTOM, tr("model"), FontId::proportional(10.5), MUTED());
    painter.text(
        pos2(r.right() - 4.0, r.bottom() - 14.0),
        Align2::RIGHT_BOTTOM,
        tf!("offset: {} {}", toolpath::trim(op.boundary_offset), unit),
        FontId::proportional(10.5),
        MUTED(),
    );
}

/// The depth of the bowl of a pit at `t` across it (0 at one edge, 1 at the other), 0 to 1.
fn bowl(t: f32) -> f32 {
    (1.0 - (2.0 * t - 1.0).powi(2)).max(0.0).sqrt()
}

/// The model's two pits from the side, and how roughing goes through them: level by level with
/// the order of the cuts numbered, or in rows that follow the surface.
pub(super) fn rough_diagram(ui: &mut Ui, op: &Op, unit: &str) {
    let Some((painter, r)) = diagram_box(ui) else { return };
    // Room above the board for the two lines of words.
    let top = r.top() + 32.0;
    let depth = r.bottom() - top - 4.0;
    // Two pits of different widths, side by side, with a rim between them.
    let pits = [(r.left() + 4.0, r.left() + 84.0), (r.left() + 112.0, r.right() - 4.0)];
    let mut surface = vec![pos2(r.left(), top)];
    for (a, b) in pits {
        surface.push(pos2(a, top));
        surface.extend((0..=16).map(|k| {
            let t = k as f32 / 16.0;
            pos2(a + t * (b - a), top + depth * bowl(t))
        }));
        surface.push(pos2(b, top));
    }
    surface.push(pos2(r.right(), top));
    // The board as a slab, the pits cut out of it in the box's own colour (a pit is convex, the whole board is not).
    painter.rect_filled(
        Rect::from_min_max(pos2(r.left(), top), r.right_bottom() + vec2(0.0, 4.0)),
        0.0,
        theme::SHEET_INK.gamma_multiply(0.25),
    );
    for (a, b) in pits {
        let bowl_points: Vec<Pos2> = (0..=16).map(|k| pos2(a + k as f32 / 16.0 * (b - a), top + depth * bowl(k as f32 / 16.0))).collect();
        painter.add(Shape::convex_polygon(bowl_points, theme::CARD(), Stroke::NONE));
    }
    painter.add(Shape::line(surface, Stroke::new(2.0, theme::CUT)));
    if op.z_level {
        paint_levels(&painter, &pits, top, depth, op.depth_first);
        let pass = if op.tool.pass_depth > 0.0 { op.tool.pass_depth } else { 1.0 };
        let level = tf!("one level: {} {}", toolpath::trim((pass * 1000.0).round() / 1000.0), unit);
        painter.text(pos2(r.right(), r.top()), Align2::RIGHT_TOP, level, FontId::proportional(10.5), MUTED());
    } else {
        // Rows: the tool runs over the surface itself, along X or Y.
        let rows: Vec<Pos2> = (0..=60)
            .map(|k| {
                let x = r.left() + k as f32 / 60.0 * r.width();
                let y = pits.iter().find(|(a, b)| x >= *a && x <= *b).map_or(top, |(a, b)| top + depth * bowl((x - a) / (b - a)));
                pos2(x, y - 3.0)
            })
            .collect();
        painter.add(Shape::line(rows, Stroke::new(2.0, ACCENT)));
        let along = if op.raster_along_x { tr("rows along X") } else { tr("rows along Y") };
        painter.text(pos2(r.right(), r.top()), Align2::RIGHT_TOP, along, FontId::proportional(10.5), MUTED());
    }
    painter.text(pos2(r.left(), top - 2.0), Align2::LEFT_BOTTOM, tr("top of the board"), FontId::proportional(10.5), MUTED());
}

/// Two levels across each pit, numbered in the order they are cut: both pits at a level before
/// the next level, or one pit all the way down before the other.
fn paint_levels(painter: &egui::Painter, pits: &[(f32, f32); 2], top: f32, depth: f32, depth_first: bool) {
    for (pit, (a, b)) in pits.iter().enumerate() {
        for level in 0..2 {
            let share = 0.3 + 0.4 * level as f32;
            let y = top + depth * share;
            // Where the bowl is deeper than this level: half the pit's width at that depth, as a share.
            let reach = (1.0 - share * share).sqrt() / 2.0;
            let (mid, from, to) = ((a + b) / 2.0, (a + b) / 2.0 - (b - a) * reach, (a + b) / 2.0 + (b - a) * reach);
            painter.line_segment([pos2(from, y), pos2(to, y)], Stroke::new(2.0, ACCENT));
            let n = if depth_first { pit * 2 + level + 1 } else { level * 2 + pit + 1 };
            painter.text(pos2(mid, y - 1.0), Align2::CENTER_BOTTOM, n.to_string(), FontId::proportional(11.0), TEXT());
        }
    }
}

/// The area finished from above: rings going in (offset) or rows at the angle typed (raster), the
/// gap between them the stepover next to a circle the size of the tool.
pub(super) fn finish_diagram(ui: &mut Ui, op: &Op, unit: &str) {
    let Some((painter, r)) = diagram_box(ui) else { return };
    let area = Rect::from_min_size(r.min, vec2(r.width() * 0.55, r.height()));
    painter.rect_stroke(area, 2.0, Stroke::new(1.5, theme::CUT), egui::StrokeKind::Inside);
    let step = if op.stepover > 0.0 { op.stepover } else { op.tool.dia * op.tool.stepover };
    // The tool drawn 26 points wide, the gap between passes in the same scale, kept visible.
    let scale = if op.tool.dia > 0.0 { 26.0 / op.tool.dia as f32 } else { 1.0 };
    let gap = (step as f32 * scale).clamp(4.0, 30.0);
    let clip = painter.with_clip_rect(area.shrink(1.0));
    let stroke = Stroke::new(1.5, ACCENT);
    if op.raster {
        let a = (op.raster_angle as f32).to_radians();
        let (along, across) = (vec2(a.cos(), -a.sin()), vec2(a.sin(), a.cos()));
        let reach = area.size().length();
        let mut off = -reach / 2.0;
        while off < reach / 2.0 {
            let c = area.center() + across * off;
            clip.line_segment([c - along * reach, c + along * reach], stroke);
            off += gap;
        }
    } else {
        let mut inset = gap / 2.0;
        while inset < area.height().min(area.width()) / 2.0 {
            clip.rect_stroke(area.shrink(inset), 3.0, stroke, egui::StrokeKind::Middle);
            inset += gap;
        }
    }
    // The tool beside the area, then in words what the passes do and their stepover.
    let side = area.right() + 10.0;
    painter.circle_stroke(pos2(side + 9.0, r.top() + 10.0), 9.0, Stroke::new(1.2, MUTED()));
    painter.text(pos2(side + 22.0, r.top() + 10.0), Align2::LEFT_CENTER, tr("tool"), FontId::proportional(10.5), MUTED());
    let words = if op.raster { tf!("rows at {}°", toolpath::trim(op.raster_angle)) } else { tr("rings").to_string() };
    painter.text(pos2(side, r.top() + 28.0), Align2::LEFT_TOP, words, FontId::proportional(10.5), TEXT());
    painter.text(pos2(side, r.top() + 42.0), Align2::LEFT_TOP, tr("stepover"), FontId::proportional(10.5), MUTED());
    let value = format!("{} {unit}", toolpath::trim((step * 1000.0).round() / 1000.0));
    painter.text(pos2(side, r.top() + 54.0), Align2::LEFT_TOP, value, FontId::proportional(10.5), MUTED());
}
