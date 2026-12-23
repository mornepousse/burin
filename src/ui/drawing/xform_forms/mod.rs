//! The form that opens for a transform (move, scale, rotate, mirror, align, join, fillet, trim...), and the line form.

use super::xform_bulk::{rejoin_all, xform_distort};
use super::xform_copies::{xform_block_copy, xform_circular_copy, xform_copy_along};
use crate::project::shapes::{classify, Class};
use crate::ui::app::*;
use crate::ui::icons::Icon;
use crate::ui::{theme, wide};
use edges::{xform_fillet, xform_join, xform_offset, xform_trim};
use egui::{vec2, RichText, Sense, Ui};
use marks::{xform_dimension, xform_wave_texture};
use placing::{xform_align, xform_mirror, xform_move, xform_rotate, xform_scale, xform_zero_only};

pub(in crate::ui::drawing) mod edges;
pub(in crate::ui::drawing) mod line_form;
pub(in crate::ui::drawing) mod marks;
pub(in crate::ui::drawing) mod placing;

impl ToolInHand {
    /// Opens the form of a transform, filled in to suit what is chosen.
    pub(in crate::ui) fn start_xform(&mut self, work: &Work, layout: &mut WindowLayout, kind: Xform) {
        let mut form = XformForm::new(kind, &work.doc.job);
        let units = work.doc.job.units;
        let remembered = self.xform_memory.iter().find(|(u, m)| *u == units && m.kind == kind).map(|(_, m)| m.clone());
        if let Some(last) = &remembered {
            form.take_settings(last);
        }
        if let Some((lo, hi)) = work.selected_bbox() {
            let middle = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
            match kind {
                Xform::Move if form.absolute || remembered.is_none() => (form.dx, form.dy) = (middle[0], middle[1]),
                Xform::Rotate => {
                    let (a, b) = work.moving_bbox().unwrap_or((lo, hi));
                    form.pivot = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
                }
                Xform::CircularCopy => (form.dx, form.dy) = (work.doc.job.width() / 2.0, work.doc.job.height() / 2.0),
                Xform::BlockCopy if remembered.is_none() => {
                    form.dx = (hi[0] - lo[0]) * 0.25;
                    form.dy = (hi[1] - lo[1]) * 0.25;
                }
                Xform::Bulk => prefill_bulk(work, &mut form),
                _ => {}
            }
        } else if kind == Xform::CircularCopy {
            (form.dx, form.dy) = (work.doc.job.width() / 2.0, work.doc.job.height() / 2.0);
        }
        self.tool = Tool2::Select;
        self.form = LeftForm::Xform(form);
        layout.show_drawing();
    }
}

impl App {
    pub(super) fn xform_form(&mut self, ui: &mut Ui, mut f: XformForm) {
        let some = !self.work.selection.shapes.is_empty();
        let unit = self.work.doc.job.unit();
        let (icon, title) = xform_title(f.kind);
        let title = if f.zero_only { crate::i18n::tr("X/Y Zero") } else { title };
        // Burin's own head: the tool's icon, large, and its name.
        let closing = crate::ui::head_with_close(ui, |ui| {
            let (r, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
            crate::ui::icons::paint(ui.painter(), r, icon, true);
            crate::ui::bold_sized(ui, title, 15.0, theme::TEXT());
        });
        let mut apply_label = Some(crate::i18n::tr("Apply"));
        match f.kind {
            Xform::WaveTexture => xform_wave_texture(ui, &mut f, some, unit, &mut apply_label),
            // The machine's zero, on its own: what it is, where it is, and where to put it.
            Xform::Move if f.zero_only => xform_zero_only(&mut self.work, ui, &mut f, unit, &mut apply_label),
            Xform::Move => xform_move(&self.work, ui, &mut f, unit),
            Xform::Scale => xform_scale(&mut self.work, ui, &mut f, unit),
            Xform::Rotate => xform_rotate(&self.work, ui, &mut f),
            Xform::Mirror => xform_mirror(&mut self.work, ui, &mut f, &mut apply_label),
            Xform::Align => xform_align(&mut self.work, ui, &mut apply_label),
            Xform::Offset => xform_offset(ui, &mut f, unit),
            Xform::BlockCopy => xform_block_copy(&self.work, ui, &mut f, unit, &mut apply_label),
            Xform::CircularCopy => xform_circular_copy(ui, &mut f, unit, &mut apply_label),
            Xform::CopyAlong => xform_copy_along(ui, &mut f, unit, &mut apply_label),
            Xform::Join => xform_join(&self.work, ui, &mut f, unit, &mut apply_label),
            Xform::Fillet => xform_fillet(ui, &mut f, unit, &mut apply_label),
            Xform::Trim => xform_trim(&self.work, ui, &mut f, &mut apply_label),
            Xform::Validate => self.drawing.check.xform_validate(&mut self.work, &mut self.drawing.rules, ui, &mut apply_label),
            Xform::Dimension => xform_dimension(ui, &mut f, unit, &mut apply_label),
            Xform::Nest => self.drawing.in_hand.form.xform_nest(&mut self.work, ui, &mut f, unit, &mut apply_label),
            Xform::Bulk => {
                apply_label = None;
                self.drawing.in_hand.bulk_form(&mut self.work, ui, &mut f, unit);
            }
            Xform::Constraints => {
                apply_label = None;
                self.drawing.rules.constraint_form(&mut self.work, ui, &mut f);
            }
            Xform::Distort => xform_distort(&mut self.drawing, &mut self.work, ui, &mut f, &mut apply_label),
            Xform::TextOnCurve => self.shape_forms.xform_text_on_curve(&mut self.work, ui, &mut f, unit, &mut apply_label),
        }
        if matches!(self.drawing.in_hand.form, LeftForm::Xform(_)) {
            self.drawing.in_hand.form = LeftForm::Xform(f.clone());
            // Kept for the next time this transform is used, in a job of this unit.
            let units = self.work.doc.job.units;
            let memory = &mut self.drawing.in_hand.xform_memory;
            memory.retain(|(u, m)| !(*u == units && m.kind == f.kind));
            memory.push((units, XformForm { nest: Default::default(), ..f.clone() }));
        }
        self.xform_footer(ui, &f, apply_label, some, closing);
    }

    /// The foot of an Xform form: the Apply and Close buttons, or the Close button alone. `closing`:
    /// the cross at the form's top was clicked, which closes it as Close does.
    fn xform_footer(&mut self, ui: &mut Ui, f: &XformForm, apply_label: Option<&'static str>, some: bool, closing: bool) {
        match apply_label {
            Some(label) => {
                let enabled = some || f.kind == Xform::WaveTexture;
                if self.shape_forms.busy_apply.is_some() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(crate::i18n::tr("Working it out..."));
                    });
                } else if apply_close(&mut self.drawing, ui, label, enabled, closing) {
                    if matches!(f.kind, Xform::Offset | Xform::WaveTexture) {
                        // Said first, then worked out two frames later, once the window shows it.
                        self.shape_forms.busy_apply = Some(2);
                        ui.ctx().request_repaint();
                    } else {
                        self.drawing.apply_xform(&mut self.work, &mut self.model3d);
                    }
                }
            }
            None => {
                ui.horizontal(|ui| {
                    ui.add_space((ui.available_width() - 80.0).max(0.0));
                    if wide(ui, crate::i18n::tr("Close"), 74.0).clicked() || closing {
                        if f.kind == Xform::Trim && f.rejoin {
                            rejoin_all(&mut self.work, &mut self.drawing.rules, f.distance.min(0.01));
                        }
                        self.drawing.in_hand.form = LeftForm::None;
                        self.drawing.check.clear();
                        self.drawing.distort.bake_envelope();
                        self.drawing.rules.picks.clear();
                        self.drawing.rules.hover_elem = None;
                    }
                });
            }
        }
    }
}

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

/// Fills the bulk form with the size of the first selected shape of each kind.
pub(super) fn prefill_bulk(work: &Work, f: &mut XformForm) {
    for v in work.chosen_vectors() {
        match classify(v) {
            Some(Class::Circle { d }) if f.bulk_d == 0.0 => f.bulk_d = d,
            Some(Class::Rectangle { w, h } | Class::Other { w, h }) if f.bulk_w == 0.0 => (f.bulk_w, f.bulk_h) = (w, h),
            _ => {}
        }
    }
}

fn apply_close(board: &mut DrawingBoard, ui: &mut Ui, apply: &str, enabled: bool, closing: bool) -> bool {
    // Enter applies.
    let mut pressed = enabled && crate::ui::drawing::draw_forms::enter_applies(board, ui);
    ui.horizontal(|ui| {
        pressed |= ui
            .add_enabled(
                enabled,
                egui::Button::new(RichText::new(apply).color(theme::ON_ACCENT).strong()).fill(theme::ACCENT).min_size(vec2(74.0, 22.0)),
            )
            .clicked();
        ui.add_space((ui.available_width() - 80.0).max(0.0));
        if wide(ui, crate::i18n::tr("Close"), 74.0).clicked() || closing {
            board.in_hand.form = LeftForm::None;
        }
    });
    pressed
}
