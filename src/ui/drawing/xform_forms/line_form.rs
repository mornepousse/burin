//! The form of the Lines and Curve tools.

use crate::ui::app::*;
use crate::ui::icons::Icon;
use crate::ui::panels::note;
use crate::ui::theme;
use crate::ui::{card, draw_pic, explain, icon_caps, number, number_from, wide, worded_button, Pic};
use egui::{vec2, Sense, Ui};

impl App {
    /// The form of the Lines and Curve tools.
    pub(in crate::ui::drawing) fn line_form(&mut self, ui: &mut Ui, mut f: DrawForm) {
        let icon = if f.kind == DrawKind::Curve { Icon::Curve } else { Icon::Lines };
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
            crate::ui::icons::paint(ui.painter(), r, icon, true);
            crate::ui::bold_sized(
                ui,
                if f.kind == DrawKind::Curve { crate::i18n::tr("Curve") } else { crate::i18n::tr("Lines") },
                15.0,
                theme::TEXT(),
            );
        });
        let last = f.points.last().copied();
        // A box being typed in when Enter comes: Enter then adds the point typed (the person: Enter
        // in a form must make what it says); the keyboard's own Enter, with no box, ends the line.
        let typing = ui.ctx().text_edit_focused();
        let mut add_typed = false;
        card(ui, |ui| {
            icon_caps(ui, Icon::Move, crate::i18n::tr("Next point"));
            let zero = self.doc.job.origin();
            let mut changed_abs = false;
            let mut changed_delta = false;
            let mut changed_polar = false;
            // Three ways to say where the next point goes, each with its picture.
            let pic = |ui: &mut Ui, pic: Pic, tip: &str| {
                let (r, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                draw_pic(ui.painter(), r, pic, theme::ACCENT);
                resp.on_hover_text(tip);
            };
            egui::Grid::new("next_point").num_columns(5).spacing([6.0, 4.0]).show(ui, |ui| {
                pic(ui, Pic::PointAt, crate::i18n::tr("At a place on the sheet"));
                ui.label("X");
                changed_abs |= number_from(ui, &mut f.next[0], zero[0], 54.0);
                ui.label("Y");
                changed_abs |= number_from(ui, &mut f.next[1], zero[1], 54.0);
                ui.end_row();
                pic(ui, Pic::PointPolar, crate::i18n::tr("In a direction, this far"));
                ui.label(crate::i18n::tr("Angle"));
                changed_polar |= number(ui, &mut f.step[0], 54.0);
                ui.label("L");
                changed_polar |= number(ui, &mut f.step[1], 54.0);
                ui.end_row();
                pic(ui, Pic::PointStep, crate::i18n::tr("So far across and up from the last point"));
                ui.label("dx");
                changed_delta |= number(ui, &mut f.delta[0], 54.0);
                ui.label("dy");
                changed_delta |= number(ui, &mut f.delta[1], 54.0);
                ui.end_row();
            });
            let from = last.unwrap_or([0.0, 0.0]);
            if changed_polar {
                let a = f.step[0].to_radians();
                f.delta = [f.step[1] * a.cos(), f.step[1] * a.sin()];
                changed_delta = true;
            }
            if changed_delta {
                f.next = [from[0] + f.delta[0], from[1] + f.delta[1]];
            }
            if changed_abs {
                f.delta = [f.next[0] - from[0], f.next[1] - from[1]];
            }
            // The angle and length follow the other boxes, but not when they were typed themselves:
            // an angle typed while the length is still 0 made no step, and its angle came back 0.
            if changed_abs || (changed_delta && !changed_polar) {
                f.step = [f.delta[1].atan2(f.delta[0]).to_degrees(), f.delta[0].hypot(f.delta[1])];
            }
            add_typed = typing && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.add_space(theme::GAP_GROUP);
            ui.horizontal(|ui| {
                if worded_button(ui, true, Icon::Lines, crate::i18n::tr("Add")).clicked() || add_typed {
                    f.points.push(f.next);
                }
                if ui.add_enabled(!f.points.is_empty(), egui::Button::new(crate::i18n::tr("Undo")).min_size(vec2(56.0, 20.0))).clicked() {
                    f.points.pop();
                }
                if ui.add_enabled(f.points.len() >= 2, egui::Button::new(crate::i18n::tr("Finish")).min_size(vec2(56.0, 20.0))).clicked() {
                    self.left = LeftForm::Draw(f.clone());
                    self.finish_line(false);
                    f.points.clear();
                }
            });
            ui.separator();
            icon_caps(ui, Icon::Select, crate::i18n::tr("Cursor Position"));
            if let Some(c) = self.view2d.cursor {
                let from = f.points.last().copied().unwrap_or([0.0, 0.0]);
                let (dx, dy) = (c[0] - from[0], c[1] - from[1]);
                let zero = self.doc.job.origin();
                ui.label(format!("X: {:.4}   Y: {:.4}", c[0] - zero[0], c[1] - zero[1]));
                ui.label(tf!("Angle: {:.2}   L: {:.4}", dy.atan2(dx).to_degrees(), dx.hypot(dy)));
                ui.label(format!("dx: {dx:.4}   dy: {dy:.4}"));
            } else {
                note(ui, crate::i18n::tr("Move over the sheet to see it here."));
            }
            ui.separator();
            let wording = crate::i18n::tr(
                "Click on the sheet to add points. Press the Space bar to finish this line \
                and start a new one. Right click to finish and leave. Click the first point to close the shape.",
            );
            explain(ui, Pic::Icon(icon), wording);
            let typing = if f.kind == DrawKind::Curve {
                crate::i18n::tr(
                    "With a point placed, type where the next one goes: the Up and Down arrows choose \
                    between a length, a length and an angle, and X and Y. Enter places it, Backspace takes the last \
                    one back. Burin's own extra.",
                )
            } else {
                crate::i18n::tr(
                    "With a point placed, type where the next one goes: the Up and Down arrows choose \
                    between a length, a length and an angle, and X and Y. Enter places it, Backspace takes the last \
                    one back. Hold the button down while placing a point and drag: the line bends there. Burin's own \
                    extra.",
                )
            };
            explain(ui, Pic::PointPolar, typing);
        });
        if matches!(self.left, LeftForm::Draw(_)) {
            self.left = LeftForm::Draw(f);
        }
        ui.horizontal(|ui| {
            ui.add_space((ui.available_width() - 80.0).max(0.0));
            if wide(ui, crate::i18n::tr("Close"), 74.0).clicked() {
                self.left = LeftForm::None;
            }
        });
    }
}
