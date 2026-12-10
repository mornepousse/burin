//! The form that opens for a transform (move, scale, rotate, mirror, align, join, fillet, trim...), and the line form.

use crate::ui::app::*;
use crate::ui::drawing::edit::{DimKind, Edge, FilletKind};
use crate::ui::icons::Icon;
use crate::ui::panels::{anchor_grid, note};
use crate::ui::theme;
use crate::ui::{card, count_box, label_widget, labelled, labelled_from, number, number_from, wide};
use egui::{vec2, RichText, Sense, TextEdit, Ui};

/// The icon and the name an Xform form shows at its head.
fn xform_title(kind: Xform) -> (Icon, &'static str) {
    match kind {
        Xform::Move => (Icon::Move, crate::i18n::tr("Move")),
        Xform::Scale => (Icon::Scale, crate::i18n::tr("Size")),
        Xform::Rotate => (Icon::Rotate, crate::i18n::tr("Rotate")),
        Xform::Mirror => (Icon::Mirror, crate::i18n::tr("Mirror")),
        Xform::Align => (Icon::Align, crate::i18n::tr("Line up")),
        Xform::Offset => (Icon::Offset, crate::i18n::tr("Offset")),
        Xform::BlockCopy => (Icon::BlockCopy, crate::i18n::tr("Copies in a grid")),
        Xform::CircularCopy => (Icon::CircularCopy, crate::i18n::tr("Copies round a point")),
        Xform::CopyAlong => (Icon::CopyAlong, crate::i18n::tr("Copy Along Vectors")),
        Xform::Join => (Icon::Join, crate::i18n::tr("Join Vectors")),
        Xform::Fillet => (Icon::Fillet, crate::i18n::tr("Create Fillets")),
        Xform::Trim => (Icon::Trim, crate::i18n::tr("Interactive Vector Trim")),
        Xform::Validate => (Icon::Validate, crate::i18n::tr("Check the drawing")),
        Xform::Dimension => (Icon::Dimension, crate::i18n::tr("Dimensions")),
        Xform::Nest => (Icon::Nest, crate::i18n::tr("Nest Parts")),
        Xform::TextOnCurve => (Icon::TextCurve, crate::i18n::tr("Text On A Curve")),
        Xform::Bulk => (Icon::Bulk, crate::i18n::tr("Modify Several Shapes")),
        Xform::Constraints => (Icon::Constraint, crate::i18n::tr("Dimensions and Rules")),
        Xform::Distort => (Icon::Distort, crate::i18n::tr("Distort Object")),
        Xform::WaveTexture => (Icon::TpTexture, crate::i18n::tr("Create Vector Texture")),
    }
}

/// The offset form: outward or inward, the distance, and the corners.
fn xform_offset(ui: &mut Ui, f: &mut XformForm, unit: &'static str) {
    use crate::ui::{explain, pictured_pills, Pic};
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        if let Some(k) = pictured_pills(
            ui,
            &[(Some(Pic::OffsetOut), crate::i18n::tr("Outward")), (Some(Pic::OffsetIn), crate::i18n::tr("Inward"))],
            if f.outward { 0 } else { 1 },
        ) {
            f.outward = k == 0;
        }
        explain(
            ui,
            if f.outward { Pic::OffsetOut } else { Pic::OffsetIn },
            if f.outward {
                crate::i18n::tr("A new outline around the shape, this far out.")
            } else {
                crate::i18n::tr("A new outline inside the shape, this far in.")
            },
        );
        labelled(ui, crate::i18n::tr("Distance"), theme::LABEL_AUTO, &mut f.distance, theme::FIELD_FORM_WIDE, unit);
        crate::ui::icon_caps(ui, Icon::Fillet, crate::i18n::tr("Corners"));
        if let Some(k) = pictured_pills(
            ui,
            &[(Some(Pic::CornersRound), crate::i18n::tr("Round corners")), (Some(Pic::CornersSharp), crate::i18n::tr("Sharp corners"))],
            usize::from(f.sharp_corners),
        ) {
            f.sharp_corners = k == 1;
        }
    });
}

impl App {
    pub fn start_xform(&mut self, kind: Xform) {
        let mut form = XformForm::new(kind, &self.doc.job);
        if let Some((lo, hi)) = self.selected_bbox() {
            let middle = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
            match kind {
                Xform::Move => (form.dx, form.dy) = (middle[0], middle[1]),
                Xform::Rotate => {
                    let (a, b) = self.moving_bbox().unwrap_or((lo, hi));
                    form.pivot = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
                }
                Xform::CircularCopy => (form.dx, form.dy) = (self.doc.job.width / 2.0, self.doc.job.height / 2.0),
                Xform::BlockCopy => {
                    form.dx = (hi[0] - lo[0]) * 0.25;
                    form.dy = (hi[1] - lo[1]) * 0.25;
                }
                Xform::Bulk => self.prefill_bulk(&mut form),
                _ => {}
            }
        } else if kind == Xform::CircularCopy {
            (form.dx, form.dy) = (self.doc.job.width / 2.0, self.doc.job.height / 2.0);
        }
        self.tool = Tool2::Select;
        self.left = LeftForm::Xform(form);
        self.show_drawing();
    }

    /// Fills the bulk form with the size of the first selected shape of each kind.
    pub fn prefill_bulk(&self, f: &mut XformForm) {
        use crate::ui::drawing::bulk::{classify, Class};
        for v in self.chosen_vectors() {
            match classify(v) {
                Some(Class::Circle { d }) if f.bulk_d == 0.0 => f.bulk_d = d,
                Some(Class::Rectangle { w, h } | Class::Other { w, h }) if f.bulk_w == 0.0 => (f.bulk_w, f.bulk_h) = (w, h),
                _ => {}
            }
        }
    }

    /// The form of the Lines and Curve tools.
    pub fn line_form(&mut self, ui: &mut Ui, mut f: DrawForm) {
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
            crate::ui::icon_caps(ui, Icon::Move, crate::i18n::tr("Next point"));
            let zero = self.doc.job.origin();
            let mut changed_abs = false;
            let mut changed_delta = false;
            let mut changed_polar = false;
            // Three ways to say where the next point goes, each with its picture.
            let pic = |ui: &mut Ui, pic: crate::ui::Pic, tip: &str| {
                let (r, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                crate::ui::draw_pic(ui.painter(), r, pic, theme::ACCENT);
                resp.on_hover_text(tip);
            };
            egui::Grid::new("next_point").num_columns(5).spacing([6.0, 4.0]).show(ui, |ui| {
                pic(ui, crate::ui::Pic::PointAt, crate::i18n::tr("At a place on the sheet"));
                ui.label("X");
                changed_abs |= number_from(ui, &mut f.next[0], zero[0], 54.0);
                ui.label("Y");
                changed_abs |= number_from(ui, &mut f.next[1], zero[1], 54.0);
                ui.end_row();
                pic(ui, crate::ui::Pic::PointPolar, crate::i18n::tr("In a direction, this far"));
                ui.label(crate::i18n::tr("Angle"));
                changed_polar |= number(ui, &mut f.step[0], 54.0);
                ui.label("L");
                changed_polar |= number(ui, &mut f.step[1], 54.0);
                ui.end_row();
                pic(ui, crate::ui::Pic::PointStep, crate::i18n::tr("So far across and up from the last point"));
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
                if crate::ui::worded_button(ui, true, Icon::Lines, crate::i18n::tr("Add")).clicked() || add_typed {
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
            crate::ui::icon_caps(ui, Icon::Select, crate::i18n::tr("Cursor Position"));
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
            crate::ui::explain(ui, crate::ui::Pic::Icon(icon), wording);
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
            crate::ui::explain(ui, crate::ui::Pic::PointPolar, typing);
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

    fn apply_close(&mut self, ui: &mut Ui, apply: &str, enabled: bool) -> bool {
        // Enter applies.
        let mut pressed = enabled && self.enter_applies(ui);
        ui.horizontal(|ui| {
            pressed |= ui
                .add_enabled(
                    enabled,
                    egui::Button::new(RichText::new(apply).color(theme::ON_ACCENT).strong()).fill(theme::ACCENT).min_size(vec2(74.0, 22.0)),
                )
                .clicked();
            ui.add_space((ui.available_width() - 80.0).max(0.0));
            if wide(ui, crate::i18n::tr("Close"), 74.0).clicked() {
                self.left = LeftForm::None;
            }
        });
        pressed
    }

    pub fn xform_form(&mut self, ui: &mut Ui, mut f: XformForm) {
        let some = !self.selected.is_empty();
        let unit = self.doc.job.unit();
        let (icon, title) = xform_title(f.kind);
        let title = if f.zero_only { crate::i18n::tr("X/Y Zero") } else { title };
        // Burin's own head: the tool's icon, large, and its name.
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
            crate::ui::icons::paint(ui.painter(), r, icon, true);
            crate::ui::bold_sized(ui, title, 15.0, theme::TEXT());
        });
        let mut apply_label = Some(crate::i18n::tr("Apply"));
        match f.kind {
            Xform::WaveTexture => self.xform_wave_texture(ui, &mut f, some, unit, &mut apply_label),
            // The machine's zero, on its own: what it is, where it is, and where to put it.
            Xform::Move if f.zero_only => self.xform_zero_only(ui, &mut f, unit, &mut apply_label),
            Xform::Move => self.xform_move(ui, &mut f, unit),
            Xform::Scale => self.xform_scale(ui, &mut f, unit),
            Xform::Rotate => self.xform_rotate(ui, &mut f),
            Xform::Mirror => self.xform_mirror(ui, &mut f, &mut apply_label),
            Xform::Align => self.xform_align(ui, &mut apply_label),
            Xform::Offset => xform_offset(ui, &mut f, unit),
            Xform::BlockCopy => self.xform_block_copy(ui, &mut f, unit, &mut apply_label),
            Xform::CircularCopy => self.xform_circular_copy(ui, &mut f, unit, &mut apply_label),
            Xform::CopyAlong => self.xform_copy_along(ui, &mut f, unit, &mut apply_label),
            Xform::Join => self.xform_join(ui, &mut f, unit, &mut apply_label),
            Xform::Fillet => self.xform_fillet(ui, &mut f, unit, &mut apply_label),
            Xform::Trim => self.xform_trim(ui, &mut f, &mut apply_label),
            Xform::Validate => self.xform_validate(ui, &mut apply_label),
            Xform::Dimension => self.xform_dimension(ui, &mut f, unit, &mut apply_label),
            Xform::Nest => self.xform_nest(ui, &mut f, unit, &mut apply_label),
            Xform::Bulk => {
                apply_label = None;
                self.bulk_form(ui, &mut f, unit);
            }
            Xform::Constraints => {
                apply_label = None;
                self.constraint_form(ui, &mut f);
            }
            Xform::Distort => self.xform_distort(ui, &mut f, &mut apply_label),
            Xform::TextOnCurve => self.xform_text_on_curve(ui, &mut f, unit, &mut apply_label),
        }
        if matches!(self.left, LeftForm::Xform(_)) {
            self.left = LeftForm::Xform(f.clone());
        }
        self.xform_footer(ui, &f, apply_label, some);
    }

    /// The machine's zero, on its own: what it is, where it is, and where to put it.
    fn xform_zero_only(&mut self, ui: &mut Ui, f: &mut XformForm, unit: &'static str, apply_label: &mut Option<&'static str>) {
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            let wording = crate::i18n::tr(
                "The X/Y zero is the point the machine takes as X0 Y0: every position in \
                the toolpaths' files is counted from it. Put it where you will set the machine's zero on the board: \
                a corner, the middle, or a point of the selected shapes.",
            );
            note(ui, wording);
            ui.horizontal(|ui| {
                crate::ui::icon_caps(ui, Icon::Select, crate::i18n::tr("Point of the selection"));
                ui.add_space(12.0);
                anchor_grid(ui, &mut f.anchor, crate::i18n::tr("Anchor"));
            });
        });
        self.zero_card(ui, f.anchor, unit);
        *apply_label = None;
    }

    /// The trim form: how to trim, and whether to join what is left.
    fn xform_trim(&mut self, ui: &mut Ui, f: &mut XformForm, apply_label: &mut Option<&'static str>) {
        use crate::ui::{explain, Pic};
        *apply_label = None;
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            let wording = crate::i18n::tr(
                "To trim overlapping vectors click on sections of vectors you want to \
                delete, or hold the button and sweep across them.",
            );
            explain(ui, Pic::Icon(Icon::Trim), wording);
            explain(
                ui,
                Pic::Icon(Icon::Delete),
                crate::i18n::tr("To delete closed non-overlapping vectors hold down the Shift key when clicking."),
            );
            ui.checkbox(&mut f.rejoin, crate::i18n::tr("Join what's left when closing"));
            if !self.doc.constraints.is_empty() {
                let wording = crate::i18n::tr(
                    "Rules stay on the edges they were on. A dimension on a shortened line \
                    takes its new length, and rules on a removed part are removed.",
                );
                note(ui, wording);
            }
        });
    }

    /// The foot of an Xform form: the Apply and Close buttons, or the Close button alone.
    fn xform_footer(&mut self, ui: &mut Ui, f: &XformForm, apply_label: Option<&'static str>, some: bool) {
        match apply_label {
            Some(label) => {
                let enabled = some || f.kind == Xform::WaveTexture;
                if self.busy_apply.is_some() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(crate::i18n::tr("Working it out..."));
                    });
                } else if self.apply_close(ui, label, enabled) {
                    if matches!(f.kind, Xform::Offset | Xform::WaveTexture) {
                        // Said first, then worked out two frames later, once the window shows it.
                        self.busy_apply = Some(2);
                        ui.ctx().request_repaint();
                    } else {
                        self.apply_xform();
                    }
                }
            }
            None => {
                ui.horizontal(|ui| {
                    ui.add_space((ui.available_width() - 80.0).max(0.0));
                    if wide(ui, crate::i18n::tr("Close"), 74.0).clicked() {
                        if f.kind == Xform::Trim && f.rejoin {
                            self.rejoin_all(f.distance.min(0.01));
                        }
                        self.left = LeftForm::None;
                        self.issues.clear();
                        self.bake_envelope();
                        self.rules.picks.clear();
                        self.rules.hover_elem = None;
                    }
                });
            }
        }
    }

    /// The settings of Xform::WaveTexture.
    fn xform_wave_texture(
        &mut self,
        ui: &mut Ui,
        f: &mut XformForm,
        some: bool,
        unit: &'static str,
        apply_label: &mut Option<&'static str>,
    ) {
        use crate::ui::icon_caps;
        *apply_label = Some(crate::i18n::tr("Create"));
        note(
            ui,
            if some {
                crate::i18n::tr("Fills the selected closed shapes. The lines show on the sheet as you change the settings.")
            } else {
                crate::i18n::tr(
                    "Fills the whole material (select closed shapes to fill only them). The lines show on \
                    the sheet as you change the settings.",
                )
            },
        );
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            icon_caps(ui, Icon::Rotate, crate::i18n::tr("Angle"));
            ui.horizontal(|ui| {
                ui.add(egui::Slider::new(&mut f.angle, -90.0..=90.0).show_value(false));
                crate::ui::number(ui, &mut f.angle, 46.0);
                ui.label(crate::i18n::tr("degrees"));
            });
            f.angle = f.angle.clamp(-90.0, 90.0);
        });
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            icon_caps(ui, Icon::Measure, crate::i18n::tr("Line spacing"));
            labelled(ui, crate::i18n::tr("Largest gap"), theme::LABEL_AUTO, &mut f.spacing, theme::FIELD_FORM, unit);
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Variation"));
                ui.add(egui::Slider::new(&mut f.wave_variation, 0.0..=0.9).show_value(false));
            });
        });
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            icon_caps(ui, Icon::TpTexture, crate::i18n::tr("Waves"));
            labelled(ui, crate::i18n::tr("Amplitude"), theme::LABEL_AUTO, &mut f.wave_amplitude, theme::FIELD_FORM, unit);
            labelled(ui, crate::i18n::tr("Length"), theme::LABEL_AUTO, &mut f.wave_length, theme::FIELD_FORM, unit);
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Noise"));
                ui.add(egui::Slider::new(&mut f.wave_noise, 0.0..=1.0).show_value(false));
            });
        });
        card(ui, |ui| {
            ui.checkbox(&mut f.wave_layer, crate::i18n::tr("Put the lines on a layer"));
            ui.add_enabled_ui(f.wave_layer, |ui| {
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("Name"));
                    ui.add(egui::TextEdit::singleline(&mut f.wave_layer_name).desired_width(120.0).hint_text(crate::i18n::tr("Texture")));
                });
            });
        });
        f.spacing = f.spacing.max(0.0);
        f.wave_length = f.wave_length.max(0.0);
    }

    /// The settings of Xform::Move.
    fn xform_move(&mut self, ui: &mut Ui, f: &mut XformForm, unit: &'static str) {
        use crate::ui::{explain, icon_caps, pictured_pills, Pic};
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.horizontal(|ui| {
                icon_caps(ui, Icon::Select, crate::i18n::tr("Held by"));
                ui.add_space(12.0);
                anchor_grid(ui, &mut f.anchor, crate::i18n::tr("Anchor"));
            });
            let before = f.absolute;
            if let Some(k) = pictured_pills(
                ui,
                &[(Some(Pic::MoveTo), crate::i18n::tr("To a place")), (Some(Pic::MoveBy), crate::i18n::tr("By a distance"))],
                if f.absolute { 0 } else { 1 },
            ) {
                f.absolute = k == 0;
            }
            if before != f.absolute {
                if f.absolute {
                    if let Some((lo, hi)) = self.selected_bbox() {
                        let at = crate::ui::drawing::edit::anchor_point(lo, hi, f.anchor);
                        (f.dx, f.dy) = (at[0], at[1]);
                    }
                } else {
                    (f.dx, f.dy) = (0.0, 0.0);
                }
            }
            explain(
                ui,
                if f.absolute { Pic::MoveTo } else { Pic::MoveBy },
                if f.absolute {
                    crate::i18n::tr("The point it's held by goes to X, Y, counted from the job's zero.")
                } else {
                    crate::i18n::tr("Everything moves X across and Y up from where it is.")
                },
            );
            // An absolute position counts from the job's origin; a relative one is only a distance.
            let zero = if f.absolute { self.doc.job.origin() } else { [0.0, 0.0] };
            ui.horizontal(|ui| {
                labelled_from(ui, "X", theme::LABEL_AXIS, &mut f.dx, zero[0], theme::FIELD_FORM_WIDER, "");
                labelled_from(ui, "Y", theme::LABEL_AXIS, &mut f.dy, zero[1], theme::FIELD_FORM_WIDER, unit);
            });
        });
    }

    /// With turned shapes chosen: whether the form follows their own box, or the sheet.
    pub(crate) fn own_box_choice(&mut self, ui: &mut Ui, f: &mut XformForm) {
        use crate::ui::{icon_caps, worded_button};
        let Some(b) = self.box_turned() else { return };
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            icon_caps(ui, Icon::Rotate, crate::i18n::tr("Turned shape"));
            let turn = crate::cam::toolpath::trim((b.angle * 10.0).round() / 10.0);
            ui.checkbox(&mut f.own_box, tf!("Follow its turn ({turn}°)"));
            if worded_button(ui, true, Icon::Rect, crate::i18n::tr("Straighten its box"))
                .on_hover_text(crate::i18n::tr("The shape stays as it is; its handles are straight on the sheet again."))
                .clicked()
            {
                self.straighten_box();
            }
        });
    }

    /// The settings of Xform::Scale.
    fn xform_scale(&mut self, ui: &mut Ui, f: &mut XformForm, unit: &'static str) {
        use crate::ui::icon_caps;
        self.own_box_choice(ui, f);
        let size = self.box_for(f).map_or([0.0, 0.0], |b| [b.hi[0] - b.lo[0], b.hi[1] - b.lo[1]]);
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.horizontal(|ui| {
                icon_caps(ui, Icon::Select, crate::i18n::tr("Grows from"));
                ui.add_space(12.0);
                anchor_grid(ui, &mut f.anchor, crate::i18n::tr("Anchor"));
            });
            icon_caps(ui, Icon::Measure, crate::i18n::tr("Size"));
            let mut w = size[0] * f.sx / 100.0;
            ui.horizontal(|ui| {
                if labelled(ui, crate::i18n::tr("Width"), theme::LABEL_SIZE_FORM, &mut w, theme::FIELD_FORM_WIDE, unit) && size[0] > 0.0 {
                    f.sx = w / size[0] * 100.0;
                }
                labelled(ui, "", theme::LABEL_INDENT_2, &mut f.sx, theme::FIELD_PERCENT, "%");
            });
            if f.keep_ratio {
                f.sy = f.sx;
            }
            let mut h = size[1] * f.sy / 100.0;
            ui.horizontal(|ui| {
                if labelled(ui, crate::i18n::tr("Height"), theme::LABEL_SIZE_FORM, &mut h, theme::FIELD_FORM_WIDE, unit) && size[1] > 0.0 {
                    f.sy = h / size[1] * 100.0;
                    if f.keep_ratio {
                        f.sx = f.sy;
                    }
                }
                labelled(ui, "", theme::LABEL_INDENT_2, &mut f.sy, theme::FIELD_PERCENT, "%");
            });
            ui.checkbox(&mut f.keep_ratio, crate::i18n::tr("Keep the proportions"));
            ui.checkbox(&mut f.each, crate::i18n::tr("Each shape on its own"));
        });
    }

    /// The settings of Xform::Rotate.
    fn xform_rotate(&mut self, ui: &mut Ui, f: &mut XformForm) {
        use crate::ui::{icon_caps, pills};
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            icon_caps(ui, Icon::Select, crate::i18n::tr("Turns around"));
            ui.horizontal(|ui| {
                let before = f.anchor;
                ui.vertical(|ui| anchor_grid(ui, &mut f.anchor, crate::i18n::tr("Pivot")));
                if f.anchor != before {
                    if let Some((lo, hi)) = self.moving_bbox() {
                        f.pivot = crate::ui::drawing::edit::anchor_point(lo, hi, f.anchor);
                    }
                }
                ui.vertical(|ui| {
                    let zero = self.doc.job.origin();
                    labelled_from(ui, "X", theme::LABEL_AXIS, &mut f.pivot[0], zero[0], theme::FIELD_PIVOT, "");
                    labelled_from(ui, "Y", theme::LABEL_AXIS, &mut f.pivot[1], zero[1], theme::FIELD_PIVOT, "");
                });
            });
            icon_caps(ui, Icon::Rotate, crate::i18n::tr("By"));
            ui.horizontal(|ui| {
                crate::ui::number(ui, &mut f.angle, 56.0);
                ui.label("°");
                let quick = [-90.0, 90.0, 180.0];
                let at = quick.iter().position(|a| (f.angle - *a).abs() < crate::geom::SAME).unwrap_or(9);
                if let Some(k) = pills(ui, &["-90°", "90°", "180°"], at) {
                    f.angle = quick[k];
                }
            });
            ui.checkbox(&mut f.each, crate::i18n::tr("Each shape on its own, around the anchor"));
        });
    }

    /// The settings of Xform::Mirror.
    fn xform_mirror(&mut self, ui: &mut Ui, f: &mut XformForm, apply_label: &mut Option<&'static str>) {
        use crate::ui::{icon_caps, pic_button, Pic};
        *apply_label = None;
        let mut go: Option<(bool, Option<Edge>, bool)> = None;
        self.own_box_choice(ui, f);
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            icon_caps(ui, Icon::Mirror, crate::i18n::tr("Flip in place"));
            ui.horizontal_wrapped(|ui| {
                if pic_button(ui, Pic::FlipLeftRight, crate::i18n::tr("Left to right")).clicked() {
                    go = Some((true, None, f.about_job));
                }
                if pic_button(ui, Pic::FlipTopBottom, crate::i18n::tr("Top to bottom")).clicked() {
                    go = Some((false, None, f.about_job));
                }
            });
            ui.checkbox(&mut f.about_job, crate::i18n::tr("Around the middle of the job"));
            icon_caps(ui, Icon::Mirror, crate::i18n::tr("Flip over an edge"));
            ui.horizontal_wrapped(|ui| {
                for (pic, name, h, edge) in [
                    (Pic::FlipEdgeLeft, crate::i18n::tr("Left"), true, Edge::Left),
                    (Pic::FlipEdgeRight, crate::i18n::tr("Right"), true, Edge::Right),
                    (Pic::FlipEdgeTop, crate::i18n::tr("Top"), false, Edge::Top),
                    (Pic::FlipEdgeBottom, crate::i18n::tr("Bottom"), false, Edge::Bottom),
                ] {
                    if pic_button(ui, pic, name).clicked() {
                        go = Some((h, Some(edge), false));
                    }
                }
            });
            ui.checkbox(&mut f.copy, crate::i18n::tr("Keep the original and flip a copy"));
        });
        if let Some((h, edge, job)) = go {
            match self.box_turned().filter(|_| f.own_box && !job) {
                Some(b) => self.mirror_in_box(b, h, edge, f.copy),
                None => self.mirror(h, edge, job, f.copy),
            }
        }
    }

    /// The settings of Xform::Align.
    fn xform_align(&mut self, ui: &mut Ui, apply_label: &mut Option<&'static str>) {
        use crate::ui::{icon_caps, pic_button, Pic};
        *apply_label = None;
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            icon_caps(ui, Icon::JobSetup, crate::i18n::tr("On the board"));
            ui.horizontal_wrapped(|ui| {
                for (pic, label, x, y) in [
                    (Pic::AlignLeft, crate::i18n::tr("Left"), Some(-1), None),
                    (Pic::AlignCentreX, crate::i18n::tr("Center X"), Some(0), None),
                    (Pic::AlignRight, crate::i18n::tr("Right"), Some(1), None),
                    (Pic::AlignTop, crate::i18n::tr("Top"), None, Some(1)),
                    (Pic::AlignCentreY, crate::i18n::tr("Center Y"), None, Some(0)),
                    (Pic::AlignBottom, crate::i18n::tr("Bottom"), None, Some(-1)),
                    (Pic::AlignCentre, crate::i18n::tr("Center"), Some(0), Some(0)),
                ] {
                    if pic_button(ui, pic, label).clicked() {
                        self.align_selected(x, y);
                    }
                }
            });
        });
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            icon_caps(ui, Icon::Select, crate::i18n::tr("On the last shape picked"));
            ui.horizontal_wrapped(|ui| {
                if pic_button(ui, Pic::AlignCentreX, "X").clicked() {
                    self.align_to_last_center(true, false);
                }
                if pic_button(ui, Pic::AlignCentre, crate::i18n::tr("Both")).clicked() {
                    self.align_to_last_center(true, true);
                }
                if pic_button(ui, Pic::AlignCentreY, "Y").clicked() {
                    self.align_to_last_center(false, true);
                }
            });
            for (label, inside) in [(crate::i18n::tr("Inside Edge"), true), (crate::i18n::tr("Outside Edge"), false)] {
                ui.label(RichText::new(label).size(12.0).color(theme::MUTED()));
                ui.horizontal_wrapped(|ui| {
                    for (pic, name, edge) in [
                        (Pic::AlignLeft, crate::i18n::tr("Left"), Edge::Left),
                        (Pic::AlignRight, crate::i18n::tr("Right"), Edge::Right),
                        (Pic::AlignTop, crate::i18n::tr("Top"), Edge::Top),
                        (Pic::AlignBottom, crate::i18n::tr("Bottom"), Edge::Bottom),
                    ] {
                        let response = pic_button(ui, pic, name);
                        label_widget(&response, &format!("{label} {name}"));
                        if response.clicked() {
                            self.align_to_last_edge(edge, inside);
                        }
                    }
                });
            }
        });
        card(ui, |ui| {
            icon_caps(ui, Icon::BlockCopy, crate::i18n::tr("Even gaps between them"));
            ui.horizontal_wrapped(|ui| {
                if pic_button(ui, Pic::SpaceAcross, crate::i18n::tr("Across")).clicked() {
                    self.space_selection(true);
                }
                if pic_button(ui, Pic::SpaceUpDown, crate::i18n::tr("Up and Down")).clicked() {
                    self.space_selection(false);
                }
            });
        });
    }

    /// The settings of Xform::Join.
    fn xform_join(&mut self, ui: &mut Ui, f: &mut XformForm, unit: &'static str, apply_label: &mut Option<&'static str>) {
        use crate::ui::{explain, icon_caps, Pic};
        *apply_label = Some(crate::i18n::tr("Join"));
        let (before, after) = self.join_counts(f.distance);
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            explain(ui, Pic::JoinEnds, crate::i18n::tr("Ends closer than the gap below are joined into one line or a closed shape."));
            labelled(ui, crate::i18n::tr("Gap"), theme::LABEL_AUTO, &mut f.distance, theme::FIELD_FORM_WIDER, unit);
            icon_caps(ui, Icon::Select, crate::i18n::tr("Shapes"));
            egui::Grid::new("join_counts").num_columns(3).show(ui, |ui| {
                ui.label("");
                ui.label(RichText::new(crate::i18n::tr("now")).color(theme::MUTED()));
                ui.label(RichText::new(crate::i18n::tr("after")).color(theme::MUTED()));
                ui.end_row();
                ui.label(crate::i18n::tr("closed"));
                ui.label(before[0].to_string());
                ui.label(RichText::new(after[0].to_string()).strong());
                ui.end_row();
                ui.label(crate::i18n::tr("open"));
                ui.label(before[1].to_string());
                ui.label(RichText::new(after[1].to_string()).strong());
                ui.end_row();
            });
        });
    }

    /// The settings of Xform::Fillet.
    fn xform_fillet(&mut self, ui: &mut Ui, f: &mut XformForm, unit: &'static str, apply_label: &mut Option<&'static str>) {
        use crate::ui::{explain, pictured_pills, Pic};
        *apply_label = None;
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            let kinds = [FilletKind::Normal, FilletKind::DogBone, FilletKind::TBone, FilletKind::Loop];
            let pics = [Pic::FilletNormal, Pic::FilletDogBone, Pic::FilletTBone, Pic::FilletLoop];
            let at = kinds.iter().position(|k| *k == f.fillet).unwrap_or(0);
            if let Some(k) = pictured_pills(
                ui,
                &[
                    (Some(pics[0]), crate::i18n::tr("Rounded")),
                    (Some(pics[1]), crate::i18n::tr("Dog-bone")),
                    (Some(pics[2]), crate::i18n::tr("T-bone")),
                    (Some(pics[3]), crate::i18n::tr("Plasma / drag knife")),
                ],
                at,
            ) {
                f.fillet = kinds[k];
            }
            explain(
                ui,
                pics[at],
                match f.fillet {
                    FilletKind::Normal => crate::i18n::tr(
                        "Click on an angled corner to change it into a circular fillet. \
                    Undo removes a fillet.",
                    ),
                    FilletKind::DogBone => crate::i18n::tr("Clears inside corners so slotted pieces fit together."),
                    FilletKind::TBone => crate::i18n::tr(
                        "The same clearance, for when the slot is the same size as the \
                    tool. It goes along the side you click nearer to: click a little on one side of the corner or \
                    the other.",
                    ),
                    FilletKind::Loop => crate::i18n::tr(
                        "A loop outside the corner, for a plasma torch or a drag knife to \
                    turn without stopping.",
                    ),
                },
            );
            labelled(ui, crate::i18n::tr("Radius or tool"), theme::LABEL_AUTO, &mut f.distance, theme::FIELD_FORM, unit);
        });
    }

    /// The settings of Xform::Validate.
    fn xform_validate(&mut self, ui: &mut Ui, apply_label: &mut Option<&'static str>) {
        use crate::ui::{draw_pic, explain, Pic};
        *apply_label = None;
        let zero = self.issues.iter().filter(|i| i.kind == crate::ui::drawing::edit::IssueKind::ZeroLength).count();
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            explain(
                ui,
                Pic::Icon(Icon::Validate),
                crate::i18n::tr("Looks for what would trouble a toolpath. With nothing selected, it looks at every visible shape."),
            );
            for (name, what, colour, kind, pic) in [
                (
                    crate::i18n::tr("Zero-length"),
                    crate::i18n::tr("a span with no length"),
                    theme::RAPID,
                    crate::ui::drawing::edit::IssueKind::ZeroLength,
                    Pic::IssueZero,
                ),
                (
                    crate::i18n::tr("Overlaps"),
                    crate::i18n::tr("lines lying on each other"),
                    theme::WARNING,
                    crate::ui::drawing::edit::IssueKind::Overlap,
                    Pic::IssueOverlap,
                ),
                (
                    crate::i18n::tr("Intersections"),
                    crate::i18n::tr("a shape crossing itself or another"),
                    theme::CUT,
                    crate::ui::drawing::edit::IssueKind::Intersection,
                    Pic::IssueCross,
                ),
            ] {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
                    ui.painter().rect_filled(r, 6.0, theme::CARD());
                    draw_pic(ui.painter(), r.shrink(4.0), pic, colour);
                    let n = self.issues.iter().filter(|i| i.kind == kind).count();
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(RichText::new(format!("{name}: {n}")).strong());
                        ui.label(RichText::new(what).size(11.0).color(theme::MUTED()));
                    });
                });
            }
            if crate::ui::worded_button(ui, true, Icon::Validate, crate::i18n::tr("Look for problems")).clicked() {
                self.validate();
            }
            if crate::ui::worded_button(ui, zero > 0, Icon::Delete, crate::i18n::tr("Remove the spans with no length")).clicked() {
                self.fix_zero_length();
            }
        });
    }

    /// The settings of Xform::Dimension.
    fn xform_dimension(&mut self, ui: &mut Ui, f: &mut XformForm, unit: &'static str, apply_label: &mut Option<&'static str>) {
        use crate::ui::{explain, icon_caps, pictured_pills, Pic};
        *apply_label = None;
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            let kinds = [DimKind::Length, DimKind::Vertical, DimKind::Horizontal];
            let at = kinds.iter().position(|k| *k == f.dim).unwrap_or(0);
            if let Some(k) = pictured_pills(
                ui,
                &[
                    (Some(Pic::DimAlong), crate::i18n::tr("Along")),
                    (Some(Pic::DimVertical), crate::i18n::tr("Up")),
                    (Some(Pic::DimHorizontal), crate::i18n::tr("Across")),
                ],
                at,
            ) {
                f.dim = kinds[k];
            }
            explain(
                ui,
                [Pic::DimAlong, Pic::DimVertical, Pic::DimHorizontal][at],
                crate::i18n::tr("Drag on the sheet from the first point to the second."),
            );
            icon_caps(ui, Icon::Text, crate::i18n::tr("Text"));
            ui.horizontal(|ui| {
                labelled(ui, crate::i18n::tr("Height"), theme::LABEL_AUTO, &mut f.size, theme::FIELD_TOOLPATH, unit);
            });
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Decimal places"));
                count_box(ui, &mut f.decimals, 44.0);
            });
            labelled(ui, crate::i18n::tr("Away from the shape"), theme::LABEL_AUTO, &mut f.distance, theme::FIELD_TOOLPATH, unit);
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Own words"));
                ui.add(TextEdit::singleline(&mut f.text).desired_width(110.0).hint_text(crate::i18n::tr("the length")));
            });
            note(ui, crate::i18n::tr("Dimensions go on a layer named Dimensions."));
            note(ui, crate::i18n::tr("A dimension chosen on the sheet shows handles: drag its ends, its line or its text."));
        });
    }
}
