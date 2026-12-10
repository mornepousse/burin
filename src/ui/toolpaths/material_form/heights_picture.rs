//! The board seen from the side, with every height of the job drawn on it.

use crate::cam::toolpath::{self};
use crate::ui::app::*;
use crate::ui::theme;
use egui::{pos2, vec2, Rect, Sense, Ui};

impl App {
    /// The board from the side, in proportion: the sacrificial board under it, the model inside,
    /// the slow-down and travel heights above it as dashed lines, the start point and the zero.
    pub(super) fn heights_picture(&self, ui: &mut Ui) {
        let unit = self.doc.job.unit();
        let job = &self.doc.job;
        let m = &self.doc.machine;
        let w = ui.available_width();
        let (area, _) = ui.allocate_exact_size(vec2(w, 120.0), Sense::hover());
        let p = ui.painter_at(area);
        p.rect_filled(area, 8.0, theme::CARD());
        let t = job.thickness.max(crate::geom::NEAR);
        let board = job.spoil_board.max(0.0);
        let above = m.safe_z().max(m.plunge_gap()).max(m.home()[2]).max(0.0);
        let total = board + t + above;
        let room = Rect::from_min_max(area.min + vec2(40.0, 16.0), area.max - vec2(58.0, 12.0));
        // The spoil board keeps at least 16 px so it stays visible; the rest is in proportion.
        let band = if board > 0.0 { ((board * room.height() as f64 / total.max(crate::geom::NEAR)) as f32).max(16.0) } else { 0.0 };
        let k = (room.height() - band) as f64 / (t + above).max(crate::geom::NEAR);
        let y = |z: f64| {
            if z >= 0.0 || board <= 0.0 {
                room.bottom() - band - (z * k) as f32
            } else {
                room.bottom() - band * (1.0 + (z / board) as f32)
            }
        };
        let (l, r) = (room.left(), room.right());
        if board > 0.0 {
            // The spoil board: MDF brown with hatching, so it reads on both the dark and light grounds.
            let sb = Rect::from_min_max(pos2(l, y(0.0)), pos2(r, y(-board)));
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
        p.rect(
            Rect::from_min_max(pos2(l, y(t)), pos2(r, y(0.0))),
            1.0,
            egui::Color32::from_rgb(255, 180, 0),
            egui::Stroke::new(1.0, egui::Color32::from_rgb(90, 28, 0)),
            egui::StrokeKind::Inside,
        );
        if let Some(model) = &self.model {
            let high = (model.max() as f64).min(t);
            let base = match m.gap_below() {
                Some(g) => g.min(t - high).max(0.0),
                None => (t - m.gap_above() - high).max(0.0),
            };
            let pts =
                vec![pos2(l + 10.0, y(base)), pos2(l + 30.0, y(base + high)), pos2(r - 30.0, y(base + high)), pos2(r - 10.0, y(base))];
            p.add(egui::Shape::line(pts, egui::Stroke::new(1.6, egui::Color32::from_rgb(90, 28, 0))));
        }
        let dashed = |z: f64, text: String, colour: egui::Color32| {
            let yy = y(t + z);
            p.extend(egui::Shape::dashed_line(&[pos2(l, yy), pos2(r, yy)], egui::Stroke::new(1.0, colour), 4.0, 3.0));
            p.text(pos2(r + 4.0, yy), egui::Align2::LEFT_CENTER, text, egui::FontId::proportional(10.5), colour);
        };
        // The two lines' words keep apart when the heights are close.
        let close = ((m.safe_z() - m.plunge_gap()) * k).abs() < 12.0;
        dashed(m.safe_z(), tf!("travel {}", toolpath::trim(m.safe_z())), theme::ACCENT);
        if close {
            let yy = y(t + m.plunge_gap());
            p.extend(egui::Shape::dashed_line(&[pos2(l, yy), pos2(r, yy)], egui::Stroke::new(1.0, theme::MUTED()), 4.0, 3.0));
            p.text(
                pos2(r + 4.0, yy + 11.0),
                egui::Align2::LEFT_CENTER,
                tf!("slow {}", toolpath::trim(m.plunge_gap())),
                egui::FontId::proportional(10.5),
                theme::MUTED(),
            );
        } else {
            dashed(m.plunge_gap(), tf!("slow {}", toolpath::trim(m.plunge_gap())), theme::MUTED());
        }
        let home = pos2(l + 12.0, y(t + m.home()[2]));
        p.circle_filled(home, 3.5, theme::ACCENT);
        p.text(
            home + vec2(7.0, 0.0),
            egui::Align2::LEFT_CENTER,
            crate::i18n::tr("start"),
            egui::FontId::proportional(10.5),
            theme::MUTED(),
        );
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
}
