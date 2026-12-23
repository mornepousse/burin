//! The form of the Lines and Curve tools.

use crate::project::{DrawForm, DrawKind};
use crate::ui::app::*;
use crate::ui::drawing::canvas::View2dState;
use crate::ui::icons::Icon;
use crate::ui::panels::note;
use crate::ui::{card, draw_pic, explain, icon_caps, number, number_from, theme, wide, worded_button, Pic};
use egui::{vec2, Sense, Ui};

impl ToolInHand {
    /// The form of the Lines and Curve tools.
    pub(in crate::ui::drawing) fn line_form(&mut self, work: &mut Work, view2d: &View2dState, ui: &mut Ui, mut f: DrawForm) {
        let icon = if f.kind == DrawKind::Curve { Icon::Curve } else { Icon::Lines };
        let closing = line_form_head(ui, f.kind, icon);
        let last = f.points.last().copied();
        // A box being typed in when Enter comes: Enter then adds the point typed (the person: Enter
        // in a form must make what it says); the keyboard's own Enter, with no box, ends the line.
        let typing = ui.ctx().text_edit_focused();
        card(ui, |ui| {
            icon_caps(ui, Icon::Move, crate::i18n::tr("Next point"));
            let zero = work.doc.job.origin();
            let changed = next_point_boxes(ui, &mut f, zero);
            follow_typed_point(&mut f, last.unwrap_or([0.0, 0.0]), changed);
            let add_typed = typing && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.add_space(theme::GAP_GROUP);
            self.line_point_buttons(work, ui, &mut f, add_typed);
            ui.separator();
            cursor_position_lines(work, view2d, ui, &f);
            ui.separator();
            line_form_help(ui, f.kind, icon);
        });
        if matches!(self.form, LeftForm::Draw(_)) {
            self.form = LeftForm::Draw(f);
        }
        ui.horizontal(|ui| {
            ui.add_space((ui.available_width() - 80.0).max(0.0));
            if wide(ui, crate::i18n::tr("Close"), 74.0).clicked() || closing {
                self.form = LeftForm::None;
            }
        });
    }

    /// The buttons that add the typed point, take the last one back, and finish the line.
    fn line_point_buttons(&mut self, work: &mut Work, ui: &mut Ui, f: &mut DrawForm, add_typed: bool) {
        ui.horizontal_wrapped(|ui| {
            if worded_button(ui, true, Icon::Lines, crate::i18n::tr("Add")).clicked() || add_typed {
                f.points.push(f.next);
            }
            if ui.add_enabled(!f.points.is_empty(), egui::Button::new(crate::i18n::tr("Undo")).min_size(vec2(56.0, 20.0))).clicked() {
                f.points.pop();
            }
            if ui.add_enabled(f.points.len() >= 2, egui::Button::new(crate::i18n::tr("Finish")).min_size(vec2(56.0, 20.0))).clicked() {
                self.form = LeftForm::Draw(f.clone());
                self.finish_line(work, false);
                f.points.clear();
            }
        });
    }
}

/// Where the pointer is on the sheet, and how far and which way from the last point.
fn cursor_position_lines(work: &Work, view: &View2dState, ui: &mut Ui, f: &DrawForm) {
    icon_caps(ui, Icon::Select, crate::i18n::tr("Cursor Position"));
    if let Some(c) = view.cursor {
        let from = f.points.last().copied().unwrap_or([0.0, 0.0]);
        let (dx, dy) = (c[0] - from[0], c[1] - from[1]);
        let zero = work.doc.job.origin();
        let job = &work.doc.job;
        ui.label(tf!("X: {}  Y: {}", job.shown(c[0] - zero[0]), job.shown(c[1] - zero[1])));
        ui.label(tf!("Angle: {:.2}   L: {}", dy.atan2(dx).to_degrees(), job.shown(dx.hypot(dy))));
        ui.label(tf!("dx: {}   dy: {}", job.shown(dx), job.shown(dy)));
    } else {
        note(ui, crate::i18n::tr("Move over the sheet to see it here."));
    }
}

/// The head of the line form: the tool's icon, large, and its name. Whether its cross was clicked.
fn line_form_head(ui: &mut Ui, kind: DrawKind, icon: Icon) -> bool {
    crate::ui::head_with_close(ui, |ui| {
        let (r, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
        crate::ui::icons::paint(ui.painter(), r, icon, true);
        crate::ui::bold_sized(
            ui,
            if kind == DrawKind::Curve { crate::i18n::tr("Curve") } else { crate::i18n::tr("Lines") },
            15.0,
            theme::TEXT(),
        );
    })
}

/// The boxes that say where the next point goes, three ways. Says which were typed in: the
/// place on the sheet, the step across and up, the angle and length.
fn next_point_boxes(ui: &mut Ui, f: &mut DrawForm, zero: [f64; 2]) -> (bool, bool, bool) {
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
    (changed_abs, changed_delta, changed_polar)
}

/// Brings the other boxes of the next point in line with the ones typed in, counting from `from`.
fn follow_typed_point(f: &mut DrawForm, from: [f64; 2], (changed_abs, mut changed_delta, changed_polar): (bool, bool, bool)) {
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
}

/// How the line tools are used, in words under the form.
fn line_form_help(ui: &mut Ui, kind: DrawKind, icon: Icon) {
    let wording = crate::i18n::tr(
        "Click on the sheet to add points. Press the Space bar to finish this line \
        and start a new one. Right click to finish and leave. Click the first point to close the shape.",
    );
    explain(ui, Pic::Icon(icon), wording);
    let typing = if kind == DrawKind::Curve {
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
}
