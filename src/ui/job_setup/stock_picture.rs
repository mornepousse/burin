//! The stock picture of the job setup form: the board drawn large, its sizes along its edges, and
//! the spots that pick the zero on the sheet and the height zero.

use crate::i18n::tr;
use crate::project::{Datum, Job};
use crate::ui::theme::{self, ACCENT, INPUT, MUTED, TEXT};
use crate::ui::*;
use egui::{pos2, vec2, Align2, Color32, FontId, Rect, Sense, Shape, Stroke, Ui};

/// How the board lies on the stock picture: its proportions, its scale and where it stands.
struct BoardPicture {
    /// The card the picture is drawn on.
    area: Rect,
    /// The board's width, depth and thickness, as shares of its longest side.
    a: f32,
    b: f32,
    t: f32,
    /// How far one unit of depth goes to the right and up the picture.
    dx: f32,
    dy: f32,
    /// Points on the screen for the longest side.
    s: f32,
    /// The foot of the board's front left edge.
    offset: egui::Pos2,
    /// Where the sizes written right of the board start.
    sizes_x: f32,
}

impl BoardPicture {
    /// Takes the picture's room in the form and works out how the board fits in it.
    fn lay_out(job: &Job, ui: &mut Ui) -> Self {
        let w = ui.available_width();
        // The board in proportion, a thin one drawn thin (but never thinner than the two height
        // spots need): its depth goes back at an angle, shortened, as on a drawing of a part.
        let big = job.width.max(job.height).max(crate::geom::SAME);
        let (a, b) = ((job.width / big) as f32, (job.height / big) as f32);
        let (dx, dy) = (0.7 * 40f32.to_radians().cos(), -0.7 * 40f32.to_radians().sin());
        let (left, right, top, bottom) = (30.0, 74.0, 16.0, 38.0);
        let s = (w - left - right) / (a + b * dx);
        // A picture too narrow for its margins would ask for more than 0.3: it gets 0.3.
        let t = ((job.thickness / big) as f32).clamp((12.0 / s.max(1e-3)).min(0.3), 0.3);
        let tall = (b * -dy + t) * s;
        let (area, _) = ui.allocate_exact_size(vec2(w, tall + top + bottom), Sense::hover());
        let offset = pos2(area.left() + left, area.top() + top + b * -dy * s + t * s);
        BoardPicture { area, a, b, t, dx, dy, s, offset, sizes_x: area.right() - right + 8.0 }
    }

    /// Where a point of the board is on the screen: across, back and up.
    fn at(&self, x: f32, y: f32, z: f32) -> egui::Pos2 {
        self.offset + vec2(x + y * self.dx, y * self.dy - z) * self.s
    }

    /// The front, the right side and the top of the board.
    fn paint_faces(&self, p: &egui::Painter) {
        let (a, b, t) = (self.a, self.b, self.t);
        let at = |x: f32, y: f32, z: f32| self.at(x, y, z);
        let edge = Stroke::new(1.0, Color32::from_rgb(90, 28, 0));
        let face = |pts: [egui::Pos2; 4], fill: Color32| {
            p.add(Shape::convex_polygon(pts.to_vec(), fill, edge));
        };
        face([at(0.0, 0.0, 0.0), at(a, 0.0, 0.0), at(a, 0.0, t), at(0.0, 0.0, t)], Color32::from_rgb(255, 122, 0));
        face([at(a, 0.0, 0.0), at(a, b, 0.0), at(a, b, t), at(a, 0.0, t)], Color32::from_rgb(224, 74, 0));
        face([at(0.0, 0.0, t), at(a, 0.0, t), at(a, b, t), at(0.0, b, t)], Color32::from_rgb(255, 180, 0));
    }

    /// Width under the front, depth beside the receding right side, thickness right of the
    /// front right edge.
    fn paint_sizes(&self, p: &egui::Painter, job: &Job) {
        let (a, b, t, dx, s) = (self.a, self.b, self.t, self.dx, self.s);
        let at = |x: f32, y: f32, z: f32| self.at(x, y, z);
        let unit = job.unit();
        let size = |v: f64| format!("{} {unit}", crate::cam::toolpath::trim(v));
        let caption = |pos: egui::Pos2, text: String, align: Align2| {
            p.text(pos, align, text, FontId::proportional(11.5), TEXT());
        };
        caption(at(a / 2.0, 0.0, 0.0) + vec2(0.0, 3.0), size(job.width), Align2::CENTER_TOP);
        let x_label = self.sizes_x;
        for (edge_mid, y, text) in [
            (at(a, b * 0.5, t), at(a, b * 0.75, t).y - 6.0, size(job.height)),
            (at(a + b * dx * 0.5, b * 0.5, t * 0.5) - vec2(b * dx * 0.5 * s, 0.0), at(a, b * 0.15, 0.0).y + 6.0, size(job.thickness)),
        ] {
            let label_at = pos2(x_label, y);
            p.line_segment([edge_mid, label_at - vec2(3.0, 0.0)], Stroke::new(1.0, MUTED()));
            caption(label_at, text, Align2::LEFT_CENTER);
        }
    }
}

impl App {
    /// The board drawn large in the logo's colours, its sizes written along its edges. The zero
    /// on the sheet is picked by clicking a corner or the middle of its top, and the height zero
    /// by clicking the top or the foot of its front edge.
    pub(super) fn stock_picture(&mut self, ui: &mut Ui) {
        let board = BoardPicture::lay_out(&self.work.doc.job, ui);
        let p = ui.painter_at(board.area);
        p.rect_filled(board.area, 8.0, theme::CARD());
        board.paint_faces(&p);
        board.paint_sizes(&p, &self.work.doc.job);
        self.height_zero_spots(ui, &p, &board);
        self.sheet_zero_spots(ui, &p, &board);
        paint_origin_words(&p, board.area, &self.work.doc.job);
    }

    /// The height zero: level with the top or the foot of the front edge, just left of it.
    fn height_zero_spots(&mut self, ui: &mut Ui, p: &egui::Painter, board: &BoardPicture) {
        let (edge_top, edge_foot) = (board.at(0.0, 0.0, board.t), board.at(0.0, 0.0, 0.0));
        let z_on_bed = self.work.doc.job.z_on_bed;
        let rail = edge_top.x - 16.0;
        p.line_segment([pos2(rail, edge_top.y), pos2(rail, edge_foot.y)], Stroke::new(1.0, MUTED()));
        for (spot, on_bed, name) in [(edge_top, false, "Z zero on the material surface"), (edge_foot, true, "Z zero on the machine bed")] {
            let dot = pos2(rail, spot.y);
            p.line_segment([dot, spot], Stroke::new(1.0, MUTED()));
            let resp = ui.interact(Rect::from_center_size(dot, vec2(16.0, 16.0)), ui.scope_id().with(name), Sense::click());
            let chosen = z_on_bed == on_bed;
            p.circle(
                dot,
                if chosen { 5.0 } else { 4.0 },
                if chosen { ACCENT } else { INPUT() },
                Stroke::new(1.0, if resp.hovered() { TEXT() } else { MUTED() }),
            );
            label_widget(&resp, tr(name));
            if resp.on_hover_text(tr(name)).clicked() {
                self.work.doc.job.z_on_bed = on_bed;
            }
        }
    }

    /// The zero on the sheet: four corners and the middle of the top.
    fn sheet_zero_spots(&mut self, ui: &mut Ui, p: &egui::Painter, board: &BoardPicture) {
        let datum = self.work.doc.job.datum;
        for (u, v, d) in [
            (0.0, 0.0, Datum::BottomLeft),
            (1.0, 0.0, Datum::BottomRight),
            (0.0, 1.0, Datum::TopLeft),
            (1.0, 1.0, Datum::TopRight),
            (0.5, 0.5, Datum::Centre),
        ] {
            let spot = board.at(u * board.a, v * board.b, board.t);
            let resp = ui.interact(
                Rect::from_center_size(spot, vec2(18.0, 18.0)),
                ui.scope_id().with(("datum", format!("{d:?}"))),
                Sense::click(),
            );
            if datum == d {
                p.circle_filled(spot, 7.0, theme::ON_ACCENT);
                p.circle_stroke(spot, 7.0, Stroke::new(2.0, Color32::WHITE));
                p.circle_filled(spot, 3.0, Color32::WHITE);
            } else {
                p.circle(spot, 4.5, Color32::from_white_alpha(if resp.hovered() { 230 } else { 150 }), Stroke::new(1.0, theme::ON_ACCENT));
            }
            label_widget(&resp, &format!("Datum {d:?}"));
            if resp.on_hover_text(tr("Put the origin here")).clicked() {
                self.work.doc.job.datum = d;
            }
        }
    }
}

/// Where the origin is, in words, at the foot of the stock picture.
fn paint_origin_words(p: &egui::Painter, area: Rect, job: &Job) {
    let where_ = match job.datum {
        Datum::BottomLeft => tr("front left"),
        Datum::BottomRight => tr("front right"),
        Datum::TopLeft => tr("back left"),
        Datum::TopRight => tr("back right"),
        Datum::Centre => tr("middle"),
        Datum::Left => tr("middle of the left side"),
        Datum::Right => tr("middle of the right side"),
        Datum::Top => tr("middle of the back"),
        Datum::Bottom => tr("middle of the front"),
    };
    let height = if job.z_on_bed { tr("on the bed") } else { tr("on top") };
    p.text(
        area.left_bottom() + vec2(8.0, -6.0),
        Align2::LEFT_BOTTOM,
        tr("Origin: {where}, Z {height}").replace("{where}", where_).replace("{height}", height),
        FontId::proportional(11.0),
        MUTED(),
    );
}
