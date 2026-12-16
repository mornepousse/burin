//! The cards of the kinds of cut that ask for a few fields only: drilling, engraving, fluting, threads, textures and mouldings.

use crate::cam::toolpath::{self, FluteEnds, Op};
use crate::ui::icons::Icon;
use crate::ui::panels::note;
use crate::ui::theme;
use crate::ui::toolpaths::clearing_diagrams::engrave_diagram;
use crate::ui::toolpaths::drill_diagrams::peck_diagram;
use crate::ui::toolpaths::carve_diagrams::{
    flats_diagram, flute_diagram, moulding_diagram, texture_diagram, thread_diagram, vcarve_diagram, whole_flat_diagram,
};
use crate::ui::{card, framed_group, labelled, labelled_count, labelled_formula};
use egui::{RichText, Ui};

pub(in crate::ui::toolpaths) fn drill_cards(ui: &mut Ui, op: &mut Op, unit: &str) {
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        crate::ui::icon_caps(ui, Icon::TpDrill, crate::i18n::tr("Drilling"));
        // Always drawn: the hole with the drill going down it, pecks or not, and the pause at the bottom.
        peck_diagram(ui, op, unit);
        framed_group(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.checkbox(&mut op.peck, crate::i18n::tr("Peck: come up to clear the chips"));
            ui.add(
                egui::Label::new(
                    RichText::new(crate::i18n::tr(
                        "Suits deep holes and sticky materials (aluminium, plastics); wood often goes through without.",
                    ))
                    .size(11.5)
                    .color(theme::TEXT()),
                )
                .wrap(),
            );
            if op.peck {
                ui.label(RichText::new(crate::i18n::tr("Between pecks, back up to")).size(12.0).color(theme::MUTED()));
                if let Some(k) = crate::ui::pills(
                    ui,
                    &[crate::i18n::tr("the start"), crate::i18n::tr("the last peck")],
                    if op.retract_to_start { 0 } else { 1 },
                ) {
                    op.retract_to_start = k == 0;
                }
                labelled(ui, crate::i18n::tr("plus a gap of"), theme::LABEL_AUTO, &mut op.retract_gap, theme::FIELD_OPTION, unit);
                note(ui, &tf!("Each peck goes {} {unit} deeper: the tool's pass depth.", toolpath::trim(op.tool.pass_depth)));
            }
        });
        framed_group(ui, |ui| {
            let mut on = op.dwell > 0.0;
            if ui.checkbox(&mut on, crate::i18n::tr("Pause at the bottom of each hole")).changed() {
                op.dwell = if on { 0.5 } else { 0.0 };
            }
            if on {
                labelled(ui, crate::i18n::tr("for"), theme::LABEL_AUTO, &mut op.dwell, theme::FIELD_OPTION, crate::i18n::tr("seconds"));
            }
        });
    });
}

pub(in crate::ui::toolpaths) fn engrave_cards(ui: &mut Ui, op: &mut Op, unit: &str) {
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        crate::ui::icon_caps(ui, Icon::TpEngrave, crate::i18n::tr("Engraving"));
        if let Some(k) = crate::ui::pictured_pills(
            ui,
            &[(Some(crate::ui::Pic::Outline), crate::i18n::tr("Outline")), (Some(crate::ui::Pic::Fill), crate::i18n::tr("Fill"))],
            usize::from(op.fill),
        ) {
            op.fill = k == 1;
        }
        // Always drawn: the line followed, or the fill with its stepover.
        engrave_diagram(ui, op, unit);
        if op.fill {
            framed_group(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                labelled(ui, crate::i18n::tr("Stepover"), theme::LABEL_AUTO, &mut op.stepover, theme::FIELD_OPTION, unit);
                if let Some(k) = crate::ui::pictured_pills(
                    ui,
                    &[
                        (Some(crate::ui::Pic::ClearOffset), crate::i18n::tr("Offset")),
                        (Some(crate::ui::Pic::Hatch), crate::i18n::tr("Hatch")),
                    ],
                    usize::from(op.hatch),
                ) {
                    op.hatch = k == 1;
                }
                if op.hatch {
                    ui.horizontal(|ui| {
                        ui.label(crate::i18n::tr("Rows at"));
                        crate::ui::number(ui, &mut op.raster_angle, 44.0);
                        ui.label("°");
                    });
                    ui.checkbox(&mut op.cross_hatch, crate::i18n::tr("Cross Hatch"));
                }
            });
        }
    });
}

pub(in crate::ui::toolpaths) fn flute_cards(ui: &mut Ui, op: &mut Op) {
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        crate::ui::icon_caps(ui, Icon::TpFlute, crate::i18n::tr("Ramps at"));
        let k = match op.flute_ends {
            FluteEnds::Both => 0,
            FluteEnds::Start => 1,
            FluteEnds::End => 2,
        };
        if let Some(k) = crate::ui::pictured_pills(
            ui,
            &[
                (Some(crate::ui::Pic::FluteBoth), crate::i18n::tr("both ends")),
                (Some(crate::ui::Pic::FluteStart), crate::i18n::tr("the start")),
                (Some(crate::ui::Pic::FluteEnd), crate::i18n::tr("the end")),
            ],
            k,
        ) {
            op.flute_ends = [FluteEnds::Both, FluteEnds::Start, FluteEnds::End][k];
        }
        framed_group(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            let mut share = op.flute_ramp as f32;
            ui.label(crate::i18n::tr("Ramp length"));
            ui.spacing_mut().slider_width = 120.0;
            let formatter = |v: f64, _: std::ops::RangeInclusive<usize>| tf!("{}%", format!("{v:.0}"));
            if ui.add(egui::Slider::new(&mut share, 1.0..=100.0).step_by(1.0).custom_formatter(formatter)).changed() {
                op.flute_ramp = share as f64;
            }
            flute_diagram(ui, op);
        });
    });
}

pub(in crate::ui::toolpaths) fn thread_cards(ui: &mut Ui, op: &mut Op, unit: &str) {
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        crate::ui::icon_caps(ui, Icon::TpThread, crate::i18n::tr("Thread"));
        if let Some(k) = crate::ui::pictured_pills(
            ui,
            &[(None, crate::i18n::tr("In a hole (nut)")), (None, crate::i18n::tr("Round a post (bolt)"))],
            usize::from(!op.thread_inside),
        ) {
            op.thread_inside = k == 0;
        }
        framed_group(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            thread_diagram(ui, op, unit);
            labelled(ui, crate::i18n::tr("Pitch"), theme::LABEL_ANGLE_ROWS, &mut op.thread_pitch, theme::FIELD_FORM_WIDER, unit);
            let mut depth = toolpath::thread_depth(op);
            if labelled(ui, crate::i18n::tr("Thread depth"), theme::LABEL_ANGLE_ROWS, &mut depth, theme::FIELD_FORM_WIDER, unit) {
                op.thread_depth = depth.max(0.0);
            }
            labelled_count(ui, crate::i18n::tr("Passes"), theme::LABEL_ANGLE_ROWS, &mut op.thread_passes, theme::FIELD_FORM_WIDER);
            op.thread_passes = op.thread_passes.max(1);
        });
        framed_group(ui, |ui| {
            ui.checkbox(&mut op.thread_left, crate::i18n::tr("Left-hand thread"));
        });
        let wording = crate::i18n::tr(
            "Each circle is the thread's outside diameter. A hole must be drilled to the \
            inside diameter first. The depth above says how long the thread is. Use a thread mill whose pitch \
            matches.",
        );
        ui.label(RichText::new(wording).size(11.5).color(theme::MUTED()));
    });
}

pub(in crate::ui::toolpaths) fn texture_cards(ui: &mut Ui, op: &mut Op, unit: &str) {
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        crate::ui::small_caps(ui, crate::i18n::tr("Texture"));
        // The drawing first, always in view: every field below changes it.
        texture_diagram(ui, op, unit);
        framed_group(ui, |ui| {
            labelled_formula(
                ui,
                crate::i18n::tr("Max. Cut"),
                theme::LABEL_TEXTURE_ROWS,
                &mut op.tex_cut[1],
                &mut op.formulas.texture_depth,
                theme::FIELD_FORM_WIDE,
                unit,
            );
            labelled(ui, crate::i18n::tr("Min. Cut"), theme::LABEL_TEXTURE_ROWS, &mut op.tex_cut[0], theme::FIELD_FORM_WIDE, unit);
        });
        framed_group(ui, |ui| {
            labelled_formula(
                ui,
                crate::i18n::tr("Max. Length"),
                theme::LABEL_TEXTURE_ROWS,
                &mut op.tex_length[1],
                &mut op.formulas.texture_length,
                theme::FIELD_FORM_WIDE,
                unit,
            );
            labelled(ui, crate::i18n::tr("Min. Length"), theme::LABEL_TEXTURE_ROWS, &mut op.tex_length[0], theme::FIELD_FORM_WIDE, unit);
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Max Overlap"));
                ui.spacing_mut().slider_width = 70.0;
                ui.add(egui::Slider::new(&mut op.tex_variation, 0.0..=0.9).show_value(false));
                ui.label(tf!("{}%", format!("{:.0}", op.tex_variation * 100.0)));
            });
        });
        framed_group(ui, |ui| {
            labelled_formula(
                ui,
                crate::i18n::tr("Stepover"),
                theme::LABEL_TEXTURE_ROWS,
                &mut op.stepover,
                &mut op.formulas.stepover,
                theme::FIELD_FORM_WIDE,
                unit,
            );
            labelled(
                ui,
                crate::i18n::tr("Angle"),
                theme::LABEL_TEXTURE_ROWS,
                &mut op.raster_angle,
                theme::FIELD_FORM_WIDE,
                crate::i18n::tr("degrees"),
            );
        });
    });
    card(ui, |ui| {
        crate::ui::small_caps(ui, crate::i18n::tr("Boundary Vector Offset"));
        framed_group(ui, |ui| {
            labelled(ui, "", theme::LABEL_INDENT_4, &mut op.boundary_offset, theme::FIELD_FORM_WIDE, unit);
        });
        note(ui, crate::i18n::tr("With no selection, the texture covers the whole job."));
    });
}

pub(in crate::ui::toolpaths) fn moulding_cards(ui: &mut Ui, op: &mut Op, unit: &str) {
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        crate::ui::icon_caps(ui, Icon::TpMoulding, crate::i18n::tr("Drive Rail"));
        ui.checkbox(&mut op.moulding_auto, crate::i18n::tr("Find the profile among the shapes"));
        if op.moulding_auto {
            let wording = crate::i18n::tr(
                "Select the rails and the profile in any order: the profile is the open \
                line, or the smallest shape. The strip each rail carves shows on the drawing. Burin's own extra.",
            );
            note(ui, wording);
        } else {
            let wording = crate::i18n::tr(
                "Select the drive rails for the toolpath followed by the profile you wish \
                to extrude. You may select multiple rails. The last selected vector is the profile.",
            );
            note(ui, wording);
        }
    });
    card(ui, |ui| {
        crate::ui::icon_caps(ui, Icon::Measure, crate::i18n::tr("Toolpath"));
        framed_group(ui, |ui| {
            moulding_diagram(ui, op, unit);
            labelled(ui, crate::i18n::tr("Gap Above Toolpath"), theme::LABEL_GAP_ROWS, &mut op.gap, theme::FIELD_TOOLPATH, unit);
            labelled(ui, crate::i18n::tr("Stepover"), theme::LABEL_GAP_ROWS, &mut op.stepover, theme::FIELD_TOOLPATH, unit);
        });
    });
}

/// The pictures of the V-carve's flats, under the cards that set how they are cleared: how the
/// flat bottoms are gone over (a flat cutter), or what the V-bit's own ring does and doesn't clear.
pub(in crate::ui::toolpaths) fn vcarve_flat_pictures(ui: &mut Ui, op: &Op, unit: &str) {
    let flat = op.flat_depth > 0.0;
    framed_group(ui, |ui| vcarve_diagram(ui, op, unit));
    if flat && op.clearance_tool.is_some() {
        framed_group(ui, |ui| flats_diagram(ui, op));
    } else if flat && op.tool.angle < toolpath::FLAT_TOOL_ANGLE {
        framed_group(ui, |ui| whole_flat_diagram(ui, op));
    }
}
