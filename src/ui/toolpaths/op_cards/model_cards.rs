//! The cards of roughing and finishing the 3D model.

use crate::cam::toolpath::{Boundary, Op, OpKind, ProfilePass};
use crate::ui::theme;
use crate::ui::toolpaths::allowance::allowance_box;
use crate::ui::toolpaths::op_cards::model_diagrams::{boundary_diagram, finish_diagram, rough_diagram};
use crate::ui::{card, framed_group, labelled};
use egui::Ui;

pub(in crate::ui::toolpaths) fn model_cards(ui: &mut Ui, op: &mut Op, unit: &str) {
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        crate::ui::small_caps(ui, crate::i18n::tr("Machining Limit Boundary"));
        ui.radio_value(&mut op.boundary, Boundary::Model, crate::i18n::tr("Model Boundary"));
        ui.radio_value(&mut op.boundary, Boundary::Material, crate::i18n::tr("Material Boundary"));
        ui.radio_value(&mut op.boundary, Boundary::Selected, crate::i18n::tr("Selected Vectors"));
        labelled(ui, crate::i18n::tr("Boundary"), theme::LABEL_BOUNDARY, &mut op.boundary_offset, theme::FIELD_FORM_WIDE, unit);
        boundary_diagram(ui, op, unit);
    });
    if op.kind == OpKind::Rough3D {
        card(ui, |ui| {
            crate::ui::small_caps(ui, crate::i18n::tr("Machining Allowance"));
            allowance_box(ui, &mut op.allowance, &mut op.formulas.allowance, crate::ui::AllowanceOn::Model, unit);
        });
        roughing_card(ui, op, unit);
    } else {
        finishing_card(ui, op, unit);
    }
}

/// How the model is roughed: level by level or in rows, and its profile pass.
fn roughing_card(ui: &mut Ui, op: &mut Op, unit: &str) {
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        crate::ui::small_caps(ui, crate::i18n::tr("Roughing Strategy"));
        ui.horizontal(|ui| {
            ui.radio_value(&mut op.z_level, true, crate::i18n::tr("Z Level"));
            ui.radio_value(&mut op.z_level, false, crate::i18n::tr("3D Raster"));
        });
        rough_diagram(ui, op, unit);
        if op.z_level {
            let tooltip = crate::i18n::tr(
                "Each separate area is roughed down to the bottom before the next, \
                rather than every area at one level before the next level: far fewer moves across the model when \
                its areas are apart.",
            );
            framed_group(ui, |ui| ui.checkbox(&mut op.depth_first, crate::i18n::tr("Depth first")).on_hover_text(tooltip));
        }
        framed_group(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Raster"));
                ui.radio_value(&mut op.raster_along_x, true, crate::i18n::tr("Along X"));
                ui.radio_value(&mut op.raster_along_x, false, crate::i18n::tr("Along Y"));
            });
        });
        framed_group(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Profile..."));
                profile_combo(ui, &mut op.profile_pass, "rough_profile");
            });
        });
    });
}

/// How the model is finished: offsets or rows, the cut direction and the stepover.
fn finishing_card(ui: &mut Ui, op: &mut Op, unit: &str) {
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        crate::ui::small_caps(ui, crate::i18n::tr("Area Machine Strategy"));
        ui.horizontal(|ui| {
            ui.radio_value(&mut op.raster, false, crate::i18n::tr("Offset"));
            ui.radio_value(&mut op.raster, true, crate::i18n::tr("Raster"));
        });
        finish_diagram(ui, op, unit);
        framed_group(ui, |ui| {
            ui.label(crate::i18n::tr("Cut Direction"));
            crate::ui::direction_pills(ui, &mut op.climb);
        });
        framed_group(ui, |ui| {
            ui.add_enabled_ui(op.raster, |ui| {
                labelled(
                    ui,
                    crate::i18n::tr("Raster"),
                    theme::LABEL_RASTER_ROWS,
                    &mut op.raster_angle,
                    theme::FIELD_FORM_WIDE,
                    crate::i18n::tr("degrees"),
                );
            });
            labelled(ui, crate::i18n::tr("Stepover"), theme::LABEL_RASTER_ROWS, &mut op.stepover, theme::FIELD_FORM_WIDE, unit);
        });
    });
}

fn profile_combo(ui: &mut Ui, value: &mut ProfilePass, salt: &str) {
    let name = |p: ProfilePass| match p {
        ProfilePass::Last => crate::i18n::tr("Last"),
        ProfilePass::First => crate::i18n::tr("First"),
        ProfilePass::None => crate::i18n::tr("No Profile Pass"),
    };
    egui::ComboBox::from_id_salt(salt).selected_text(name(*value)).width(120.0).show_ui(ui, |ui| {
        for p in [ProfilePass::Last, ProfilePass::First, ProfilePass::None] {
            ui.selectable_value(value, p, name(p));
        }
    });
}
