//! The forms that add to the drawing: dimensions and the wave texture.

use crate::ui::app::*;
use crate::ui::drawing::types::DimKind;
use crate::ui::icons::Icon;
use crate::ui::panels::note;
use crate::ui::theme;
use crate::ui::{card, count_box, explain, icon_caps, labelled, number, pictured_pills, Pic};
use egui::{TextEdit, Ui};

impl App {
    /// The settings of Xform::Dimension.
    pub(super) fn xform_dimension(&mut self, ui: &mut Ui, f: &mut XformForm, unit: &'static str, apply_label: &mut Option<&'static str>) {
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

    /// The settings of Xform::WaveTexture.
    pub(super) fn xform_wave_texture(
        &mut self,
        ui: &mut Ui,
        f: &mut XformForm,
        some: bool,
        unit: &'static str,
        apply_label: &mut Option<&'static str>,
    ) {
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
                number(ui, &mut f.angle, 46.0);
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
}
