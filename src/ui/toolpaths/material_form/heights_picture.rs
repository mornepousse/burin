//! The board seen from the side, with every height of the job drawn on it.

use crate::cam::toolpath::{self, Machine};
use crate::geom::NEAR;
use crate::project::Job;
use crate::ui::app::*;
use crate::ui::theme;
use egui::{pos2, vec2, Painter, Rect, Sense, Ui};

/// The side view's place and scale: how a height of the job becomes a line of the picture.
struct SideView {
    /// Where the boards and the heights above them are drawn.
    room: Rect,
    /// The sacrificial board's height in the picture, in points.
    band: f32,
    /// Points for one unit of height, above the sacrificial board.
    k: f64,
    /// The sacrificial board's thickness.
    board: f64,
    /// The material's thickness.
    t: f64,
}

impl SideView {
    /// The scale that fits the sacrificial board, the material and the heights above it in `area`,
    /// leaving `words` points at the right for the words of the heights.
    fn fitting(job: &Job, m: &Machine, area: Rect, words: f32) -> SideView {
        let t = job.thickness().max(NEAR);
        let board = job.spoil_board().max(0.0);
        let above = m.safe_z().max(m.plunge_gap()).max(m.home()[2]).max(0.0);
        let total = board + t + above;
        // The boards never narrower than a third of the picture, however long the words.
        let right = (words + 8.0).min(area.width() * 2.0 / 3.0 - 40.0).max(58.0);
        let room = Rect::from_min_max(area.min + vec2(40.0, 16.0), area.max - vec2(right, 12.0));
        // The spoil board keeps at least 16 px so it stays visible; the rest is in proportion.
        let band = if board > 0.0 { ((board * room.height() as f64 / total.max(NEAR)) as f32).max(16.0) } else { 0.0 };
        let k = (room.height() - band) as f64 / (t + above).max(NEAR);
        SideView { room, band, k, board, t }
    }

    /// Where a height counted from the material's bottom is in the picture.
    fn y(&self, z: f64) -> f32 {
        if z >= 0.0 || self.board <= 0.0 {
            self.room.bottom() - self.band - (z * self.k) as f32
        } else {
            self.room.bottom() - self.band * (1.0 + (z / self.board) as f32)
        }
    }

    /// The spoil board: MDF brown with hatching, so it reads on both the dark and light grounds.
    fn paint_spoil_board(&self, p: &Painter) {
        let (l, r, board) = (self.room.left(), self.room.right(), self.board);
        let sb = Rect::from_min_max(pos2(l, self.y(0.0)), pos2(r, self.y(-board)));
        let edge = egui::Color32::from_rgb(70, 42, 20);
        p.rect_filled(sb, 1.0, egui::Color32::from_rgb(168, 118, 72));
        let hatch = p.with_clip_rect(sb);
        let mut x = sb.left() - sb.height();
        while x < sb.right() {
            hatch.line_segment(
                [pos2(x, sb.bottom()), pos2(x + sb.height(), sb.top())],
                egui::Stroke::new(1.0, egui::Color32::from_rgb(120, 80, 45)),
            );
            x += 6.0;
        }
        p.rect_stroke(sb, 1.0, egui::Stroke::new(1.0, edge), egui::StrokeKind::Inside);
        p.text(
            pos2(r + 4.0, sb.center().y),
            egui::Align2::LEFT_CENTER,
            tf!("spoil {}", toolpath::trim(board)),
            egui::FontId::proportional(10.5),
            egui::Color32::from_rgb(190, 135, 85),
        );
    }

    /// The 3D model inside the material, `highest` being its highest point.
    fn paint_model(&self, p: &Painter, m: &Machine, highest: f64) {
        let (l, r, t) = (self.room.left(), self.room.right(), self.t);
        let high = highest.min(t);
        let base = match m.gap_below() {
            Some(g) => g.min(t - high).max(0.0),
            None => (t - m.gap_above() - high).max(0.0),
        };
        let pts = vec![
            pos2(l + 10.0, self.y(base)),
            pos2(l + 30.0, self.y(base + high)),
            pos2(r - 30.0, self.y(base + high)),
            pos2(r - 10.0, self.y(base)),
        ];
        p.add(egui::Shape::line(pts, egui::Stroke::new(1.6, egui::Color32::from_rgb(90, 28, 0))));
    }

    /// A height above the material as a dashed line, with its words at the right.
    fn dashed(&self, p: &Painter, z: f64, text: String, colour: egui::Color32) {
        let (l, r) = (self.room.left(), self.room.right());
        let yy = self.y(self.t + z);
        p.extend(egui::Shape::dashed_line(&[pos2(l, yy), pos2(r, yy)], egui::Stroke::new(1.0, colour), 4.0, 3.0));
        p.text(pos2(r + 4.0, yy), egui::Align2::LEFT_CENTER, text, egui::FontId::proportional(10.5), colour);
    }

    /// The travel and slow-down heights as dashed lines.
    fn paint_fast_heights(&self, p: &Painter, m: &Machine) {
        let (l, r, t) = (self.room.left(), self.room.right(), self.t);
        // The two lines' words keep apart when the heights are close.
        let close = ((m.safe_z() - m.plunge_gap()) * self.k).abs() < 12.0;
        self.dashed(p, m.safe_z(), tf!("travel {}", toolpath::trim(m.safe_z())), theme::ACCENT);
        if close {
            let yy = self.y(t + m.plunge_gap());
            p.extend(egui::Shape::dashed_line(&[pos2(l, yy), pos2(r, yy)], egui::Stroke::new(1.0, theme::MUTED()), 4.0, 3.0));
            p.text(
                pos2(r + 4.0, yy + 11.0),
                egui::Align2::LEFT_CENTER,
                tf!("slow {}", toolpath::trim(m.plunge_gap())),
                egui::FontId::proportional(10.5),
                theme::MUTED(),
            );
        } else {
            self.dashed(p, m.plunge_gap(), tf!("slow {}", toolpath::trim(m.plunge_gap())), theme::MUTED());
        }
    }
}

/// How wide the widest of the words written at the right of the picture is, in points.
fn widest_words(p: &Painter, job: &Job, m: &Machine, unit: &str) -> f32 {
    let words = [
        tf!("travel {}", toolpath::trim(m.safe_z())),
        tf!("slow {}", toolpath::trim(m.plunge_gap())),
        tf!("spoil {}", toolpath::trim(job.spoil_board().max(0.0))),
        format!("{} {unit}", toolpath::trim(job.thickness().max(NEAR))),
    ];
    words.into_iter().map(|w| p.layout_no_wrap(w, egui::FontId::proportional(10.5), theme::TEXT()).size().x).fold(0.0, f32::max)
}

/// The board from the side, in proportion: the sacrificial board under it, the model inside,
/// the slow-down and travel heights above it as dashed lines, the start point and the zero.
pub(super) fn heights_picture(work: &Work, ui: &mut Ui) {
    let unit = work.doc.job.unit();
    let job = &work.doc.job;
    let m = &work.doc.machine;
    let w = ui.available_width();
    let (area, _) = ui.allocate_exact_size(vec2(w, 120.0), Sense::hover());
    let p = ui.painter_at(area);
    p.rect_filled(area, 8.0, theme::CARD());
    let view = SideView::fitting(job, m, area, widest_words(&p, job, m, unit));
    let (l, r, t) = (view.room.left(), view.room.right(), view.t);
    let y = |z: f64| view.y(z);
    if view.board > 0.0 {
        view.paint_spoil_board(&p);
    }
    p.rect(
        Rect::from_min_max(pos2(l, y(t)), pos2(r, y(0.0))),
        1.0,
        egui::Color32::from_rgb(255, 180, 0),
        egui::Stroke::new(1.0, egui::Color32::from_rgb(90, 28, 0)),
        egui::StrokeKind::Inside,
    );
    if let Some(model) = &work.model {
        view.paint_model(&p, m, model.max() as f64);
    }
    view.paint_fast_heights(&p, m);
    let home = pos2(l + 12.0, y(t + m.home()[2]));
    p.circle_filled(home, 3.5, theme::ACCENT);
    p.text(home + vec2(7.0, 0.0), egui::Align2::LEFT_CENTER, crate::i18n::tr("start"), egui::FontId::proportional(10.5), theme::MUTED());
    let zero_y = if job.z_on_bed { y(0.0) } else { y(t) };
    p.text(pos2(l - 6.0, zero_y), egui::Align2::RIGHT_CENTER, "Z0", egui::FontId::proportional(11.0), theme::TEXT());
    p.text(
        pos2(r + 4.0, (y(t) + y(0.0)) / 2.0),
        egui::Align2::LEFT_CENTER,
        format!("{} {unit}", toolpath::trim(t)),
        egui::FontId::proportional(10.5),
        theme::TEXT(),
    );
}
