//! The rulers along the top and the left of the drawing, and its scroll bars.

use super::{Camera2d, View2dState, SCROLL_BAR_WIDTH};
use crate::geom::{self};
use crate::project::{Doc, Job};
use crate::ui::theme;
use egui::{pos2, vec2, Align2, FontId, Pos2, Rect, Sense, Shape, Stroke, StrokeKind};

/// How a ruler's marks are drawn: how far apart, and in what ink.
struct RulerMarks {
    /// The distance between two small ticks, in job units.
    minor: f64,
    /// Every this many ticks has a number: 10 in millimetres, as the grid, 16 in inches.
    per_number: i64,
    tick: Stroke,
    font: FontId,
    text_c: egui::Color32,
}

/// The two scroll bars: their troughs, their thumbs, and the length each one scrolls over.
struct ScrollBars {
    bar_h: Rect,
    bar_v: Rect,
    total_x: f32,
    total_y: f32,
    thumb_w: f32,
    thumb_h: f32,
    h_thumb: Rect,
    v_thumb: Rect,
}

impl Camera2d {
    pub(super) fn scrollbars(&mut self, job: &Job, ui: &egui::Ui, sheet: Rect) {
        let bars = self.scroll_bars(job, sheet);
        let ScrollBars { bar_h, bar_v, total_x, total_y, thumb_w, thumb_h, .. } = bars;

        let painter = ui.painter();
        let trough = theme::CHROME();
        let thumb_fill = theme::BUTTON();
        let thumb_line = Stroke::NONE;
        for bar in [bar_h, bar_v] {
            painter.rect_filled(bar, 0.0, trough);
        }
        for t in [bars.h_thumb, bars.v_thumb] {
            painter.rect(t, 4.0, thumb_fill, thumb_line, StrokeKind::Inside);
        }
        let arrow = theme::MUTED();
        let tri = |c: Pos2, dir: egui::Vec2| {
            let side = vec2(-dir.y, dir.x);
            Shape::convex_polygon(vec![c + dir * 3.0, c - dir * 2.0 + side * 3.0, c - dir * 2.0 - side * 3.0], arrow, Stroke::NONE)
        };
        let arrows = [
            (Rect::from_min_size(bar_h.left_top(), vec2(16.0, SCROLL_BAR_WIDTH)), vec2(-1.0, 0.0)),
            (Rect::from_min_size(bar_h.right_top() - vec2(16.0, 0.0), vec2(16.0, SCROLL_BAR_WIDTH)), vec2(1.0, 0.0)),
            (Rect::from_min_size(bar_v.left_top(), vec2(SCROLL_BAR_WIDTH, 16.0)), vec2(0.0, -1.0)),
            (Rect::from_min_size(bar_v.left_bottom() - vec2(0.0, 16.0), vec2(SCROLL_BAR_WIDTH, 16.0)), vec2(0.0, 1.0)),
        ];
        let mut shift = egui::Vec2::ZERO;
        for (i, (r, dir)) in arrows.iter().enumerate() {
            painter.add(tri(r.center(), *dir));
            if ui.interact(*r, ui.scope_id().with(("arrow", i)), Sense::click()).clicked() {
                shift -= *dir * 40.0;
            }
        }
        let h_resp = ui.interact(bar_h.shrink2(vec2(16.0, 0.0)), ui.scope_id().with("hbar"), Sense::drag());
        if h_resp.dragged() {
            shift.x -= h_resp.drag_delta().x * total_x / (bar_h.width() - 32.0 - thumb_w).max(1.0);
        }
        let v_resp = ui.interact(bar_v.shrink2(vec2(0.0, 16.0)), ui.scope_id().with("vbar"), Sense::drag());
        if v_resp.dragged() {
            shift.y -= v_resp.drag_delta().y * total_y / (bar_v.height() - 32.0 - thumb_h).max(1.0);
        }
        if shift != egui::Vec2::ZERO {
            self.origin += shift;
            self.auto_fit = false;
        }
    }

    /// Where the two scroll bars and their thumbs are, for the view as it stands.
    fn scroll_bars(&self, job: &Job, sheet: Rect) -> ScrollBars {
        let (w, h) = (job.width() as f32 * self.scale, job.height() as f32 * self.scale);
        // The scrollable range: the sheet plus one view on each side.
        let bar_h = Rect::from_min_max(pos2(sheet.left(), sheet.bottom()), pos2(sheet.right(), sheet.bottom() + SCROLL_BAR_WIDTH));
        let total_x = w + 2.0 * sheet.width();
        // A view not yet given its size (the first frame) may have none: the thumbs then stay 30 long.
        let thumb_w = (sheet.width() / total_x * bar_h.width() * 1.6).clamp(30.0, bar_h.width().max(30.0));
        let pos_x = (sheet.left() - self.origin.x + sheet.width()) / total_x;
        let bar_v = Rect::from_min_max(pos2(sheet.right(), sheet.top()), pos2(sheet.right() + SCROLL_BAR_WIDTH, sheet.bottom()));
        let total_y = h + 2.0 * sheet.height();
        let thumb_h = (sheet.height() / total_y * bar_v.height() * 1.6).clamp(30.0, bar_v.height().max(30.0));
        let pos_y = (self.origin.y - h - sheet.top() + sheet.height()) / total_y;
        let h_thumb = Rect::from_min_size(
            pos2(bar_h.left() + 16.0 + (bar_h.width() - 32.0 - thumb_w) * pos_x.clamp(0.0, 1.0), bar_h.top() + 1.0),
            vec2(thumb_w, SCROLL_BAR_WIDTH - 2.0),
        );
        let v_thumb = Rect::from_min_size(
            pos2(bar_v.left() + 1.0, bar_v.top() + 16.0 + (bar_v.height() - 32.0 - thumb_h) * (1.0 - pos_y.clamp(0.0, 1.0))),
            vec2(SCROLL_BAR_WIDTH - 2.0, thumb_h),
        );
        ScrollBars { bar_h, bar_v, total_x, total_y, thumb_w, thumb_h, h_thumb, v_thumb }
    }
}

/// How long tick number `i` is. In millimetres the ruler is cut in tenths, as the grid is: the
/// longest every tenth, a middle one at the half. In inches, in sixteenths: shorter at each halving.
fn tick_len(i: i64, per_number: i64) -> f32 {
    if per_number == 10 {
        return if i % 10 == 0 {
            10.0
        } else if i % 5 == 0 {
            6.0
        } else {
            3.0
        };
    }
    if i % 16 == 0 {
        10.0
    } else if i % 8 == 0 {
        8.0
    } else if i % 4 == 0 {
        6.0
    } else if i % 2 == 0 {
        4.0
    } else {
        2.5
    }
}

pub(super) fn paint_rulers(view2d: &View2dState, doc: &Doc, ui: &egui::Ui, full: Rect, sheet: Rect) {
    let painter = ui.painter_at(full);
    // On the bottom side of a two-sided job the rulers turn orange.
    let bottom = doc.job.two_sided && doc.active_face == 1;
    let bg = if bottom { theme::BOTTOM_RULER } else { theme::CHROME() };
    let top = Rect::from_min_max(pos2(sheet.left(), full.top()), pos2(sheet.right(), sheet.top()));
    let left = Rect::from_min_max(pos2(full.left(), sheet.top()), pos2(sheet.left(), sheet.bottom()));
    painter.rect_filled(top, 0.0, bg);
    painter.rect_filled(left, 0.0, bg);
    let corner = Rect::from_min_max(full.min, sheet.min);
    painter.rect_filled(corner, 0.0, theme::CHROME());
    painter.rect_stroke(corner.shrink(4.0), 0.0, Stroke::new(1.0, theme::LINE()), StrokeKind::Inside);
    let edge = Stroke::new(1.0, theme::LINE());
    painter.line_segment([top.left_bottom(), top.right_bottom()], edge);
    painter.line_segment([left.right_top(), left.right_bottom()], edge);

    let major = geom::nice_step(170.0 / view2d.camera.scale as f64);
    let per_number = if doc.job.units == crate::project::Units::Mm { 10 } else { 16 };
    let marks = RulerMarks {
        minor: major / per_number as f64,
        per_number,
        tick: Stroke::new(1.0, if bottom { theme::SHEET_INK } else { theme::FAINT() }),
        font: FontId::proportional(12.0),
        text_c: if bottom { theme::SHEET_INK } else { theme::MUTED() },
    };
    paint_top_ruler_marks(&view2d.camera, doc, &painter, top, &marks);
    paint_left_ruler_marks(&view2d.camera, doc, &painter, left, &marks);
    if let Some(c) = view2d.cursor {
        let p = view2d.camera.to_screen(c);
        let mark = Stroke::new(1.0, theme::ACCENT);
        painter.line_segment([pos2(p.x, top.top()), pos2(p.x, top.bottom())], mark);
        painter.line_segment([pos2(left.left(), p.y), pos2(left.right(), p.y)], mark);
    }
}

/// The top ruler's ticks and numbers.
fn paint_top_ruler_marks(camera: &Camera2d, doc: &Doc, painter: &egui::Painter, top: Rect, marks: &RulerMarks) {
    let minor = marks.minor;
    // The numbers count from the job's origin.
    let zero = doc.job.origin();
    let (x0, x1) = (camera.to_world(top.left_bottom())[0] - zero[0], camera.to_world(top.right_bottom())[0] - zero[0]);
    let mut i = (x0 / minor).floor() as i64;
    while i as f64 * minor <= x1 {
        let x = i as f64 * minor;
        let sx = camera.to_screen([x + zero[0], 0.0]).x;
        if camera.scale as f64 * minor >= 3.0 || i % marks.per_number == 0 {
            painter.line_segment([pos2(sx, top.bottom() - tick_len(i, marks.per_number)), pos2(sx, top.bottom())], marks.tick);
        }
        if i % marks.per_number == 0 {
            painter.text(pos2(sx + 2.0, top.top() + 1.0), Align2::LEFT_TOP, format!("{x:.1}"), marks.font.clone(), marks.text_c);
        }
        i += 1;
    }
}

/// The left ruler's ticks and numbers, the numbers written upwards.
fn paint_left_ruler_marks(camera: &Camera2d, doc: &Doc, painter: &egui::Painter, left: Rect, marks: &RulerMarks) {
    let minor = marks.minor;
    let zero = doc.job.origin();
    let (y0, y1) = (camera.to_world(left.right_bottom())[1] - zero[1], camera.to_world(left.right_top())[1] - zero[1]);
    let mut i = (y0 / minor).floor() as i64;
    while i as f64 * minor <= y1 {
        let y = i as f64 * minor;
        let sy = camera.to_screen([0.0, y + zero[1]]).y;
        if camera.scale as f64 * minor >= 3.0 || i % marks.per_number == 0 {
            painter.line_segment([pos2(left.right() - tick_len(i, marks.per_number), sy), pos2(left.right(), sy)], marks.tick);
        }
        if i % marks.per_number == 0 {
            let galley = painter.layout_no_wrap(format!("{y:.1}"), marks.font.clone(), marks.text_c);
            let at = pos2(left.left() + 2.0, sy - 2.0);
            painter.add(egui::epaint::TextShape::new(at, galley, marks.text_c).with_angle(-std::f32::consts::FRAC_PI_2));
        }
        i += 1;
    }
}
