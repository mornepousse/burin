//! The cards of the toolpath operation form that belong to one kind of operation (drill, engrave, photo, thread, texture, moulding, model...).

use crate::cam::toolpath::{self, Boundary, FluteEnds, Op, OpKind, ProfilePass};
use crate::model3d::relief::ToolKind;
use crate::ui::app::*;
use crate::ui::icons::Icon;
use crate::ui::panels::note;
use crate::ui::theme;
use crate::ui::toolpaths::allowance::allowance_box;
use crate::ui::{bold, card, count_box, labelled, labelled_formula};
use egui::{RichText, Ui};

/// The kinds of tool a V-Carve can carve with: not an end mill or a drill.
pub(crate) fn vcarve_can_use(kind: ToolKind) -> bool {
    !matches!(kind, ToolKind::EndMill | ToolKind::Drill)
}

/// The kinds of tool a V-Carve can clear its flat areas with: an end mill, a ball nose or an
/// engraving tool (not a V-bit, not a drill).
pub(crate) fn vcarve_clearing_can_use(kind: ToolKind) -> bool {
    matches!(kind, ToolKind::EndMill | ToolKind::BallNose | ToolKind::Engraving)
}

pub(super) fn drill_cards(ui: &mut Ui, op: &mut Op, unit: &str) {
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        crate::ui::icon_caps(ui, Icon::TpDrill, crate::i18n::tr("Drilling"));
        ui.checkbox(&mut op.peck, crate::i18n::tr("Peck: come up to clear the chips"));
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
        let mut on = op.dwell > 0.0;
        if ui.checkbox(&mut on, crate::i18n::tr("Pause at the bottom of each hole")).changed() {
            op.dwell = if on { 0.5 } else { 0.0 };
        }
        if on {
            labelled(ui, crate::i18n::tr("for"), theme::LABEL_AUTO, &mut op.dwell, theme::FIELD_OPTION, crate::i18n::tr("seconds"));
        }
    });
}

pub(super) fn engrave_cards(ui: &mut Ui, op: &mut Op, unit: &str) {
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
        if op.fill {
            labelled(ui, crate::i18n::tr("Stepover"), theme::LABEL_AUTO, &mut op.stepover, theme::FIELD_OPTION, unit);
            if let Some(k) = crate::ui::pictured_pills(
                ui,
                &[(Some(crate::ui::Pic::ClearOffset), crate::i18n::tr("Offset")), (Some(crate::ui::Pic::Hatch), crate::i18n::tr("Hatch"))],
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
        }
    });
}

pub(super) fn flute_cards(ui: &mut Ui, op: &mut Op) {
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
        let mut share = op.flute_ramp as f32;
        ui.label(crate::i18n::tr("Ramp length"));
        ui.spacing_mut().slider_width = 120.0;
        if ui.add(egui::Slider::new(&mut share, 1.0..=100.0).step_by(1.0).custom_formatter(|v, _| format!("{v:.0}%"))).changed() {
            op.flute_ramp = share as f64;
        }
    });
}

impl App {
    /// Photo V-carve: placing a picture on the job, and choosing which of those placed is carved.
    fn photo_picture(&mut self, ui: &mut Ui, op: &mut Op) {
        // A picture to carve, placed on the job like one to trace.
        let place = crate::ui::worded_button(
            ui,
            true,
            Icon::ReliefPicture,
            if self.doc.bitmaps.is_empty() { crate::i18n::tr("Place a picture...") } else { crate::i18n::tr("Place another picture...") },
        );
        if place.clicked() {
            if let Some(path) = crate::platform::FileDialog::new()
                .add_filter(crate::i18n::tr("Picture"), &crate::ui::files::importing::PICTURES)
                .pick_file()
            {
                match self.import_bitmap(&path) {
                    Ok(()) => {
                        let kept = op.photo.clone();
                        op.photo = self.photo_source(self.doc.bitmaps.len() - 1).map(|mut p| {
                            if let Some(k) = kept {
                                p.keep_look_of(&k);
                            }
                            p
                        });
                    }
                    Err(e) => self.message = Some(e),
                }
            }
        }
        if self.doc.bitmaps.is_empty() {
            return;
        }
        let chosen = op.photo.as_ref().and_then(|p| self.doc.bitmaps.iter().position(|b| b.file == p.file));
        let shown = chosen.map_or_else(|| crate::i18n::tr("Choose...").to_string(), |i| self.doc.bitmaps[i].name.clone());
        let mut pick = None;
        egui::ComboBox::from_id_salt("photo-picture").selected_text(shown).width(ui.available_width() - 8.0).show_ui(ui, |ui| {
            for (i, b) in self.doc.bitmaps.iter().enumerate() {
                if ui.selectable_label(chosen == Some(i), &b.name).clicked() {
                    pick = Some(i);
                }
            }
        });
        if let Some(i) = pick {
            let kept = op.photo.clone();
            op.photo = self.photo_source(i).map(|mut p| {
                if let Some(k) = kept {
                    p.keep_look_of(&k);
                }
                p
            });
        }
    }

    /// Photo V-carve: which picture, which parts go deep, the lines' direction and spacing.
    pub(super) fn photo_cards(&mut self, ui: &mut Ui, op: &mut Op, unit: &str) {
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            crate::ui::icon_caps(ui, Icon::TpPhoto, crate::i18n::tr("Picture"));
            let from_model = op.photo.as_ref().is_some_and(|p| p.from_model);
            if from_model || !self.doc.components.is_empty() {
                if let Some(k) = crate::ui::pictured_pills(
                    ui,
                    &[
                        (Some(crate::ui::Pic::SourcePicture), crate::i18n::tr("A picture")),
                        (Some(crate::ui::Pic::SourceModel), crate::i18n::tr("The 3D model")),
                    ],
                    usize::from(from_model),
                ) {
                    let kept = op.photo.take().unwrap_or_default();
                    let mut source = if k == 1 { Some(self.photo_of_model()) } else { self.photo_source(self.pictures.active) };
                    if let Some(p) = &mut source {
                        p.keep_look_of(&kept);
                    }
                    op.photo = source;
                }
            }
            if !op.photo.as_ref().is_some_and(|p| p.from_model) {
                self.photo_picture(ui, op);
            }
            let Some(src) = op.photo.as_mut() else { return };
            let sits = if src.from_model {
                crate::i18n::tr("The whole model seen from above, lit from the top left. Chosen shapes keep the carving inside them.")
                    .to_string()
            } else {
                tf!(
                    "{} × {} {unit}, where the picture sits on the job. Chosen shapes keep the carving inside them.",
                    toolpath::trim((src.size[0] * 10.0).round() / 10.0),
                    toolpath::trim((src.size[1] * 10.0).round() / 10.0)
                )
            };
            ui.label(RichText::new(sits).size(11.5).color(theme::MUTED()));
            if let Some(k) = crate::ui::pictured_pills(
                ui,
                &[
                    (Some(crate::ui::Pic::PhotoLines), crate::i18n::tr("Lines")),
                    (Some(crate::ui::Pic::PhotoSketch), crate::i18n::tr("Pencil drawing")),
                ],
                usize::from(src.sketch),
            ) {
                src.sketch = k == 1;
            }
            if src.sketch {
                crate::ui::explain(
                    ui,
                    crate::ui::Pic::PhotoSketch,
                    crate::i18n::tr(
                        "Like a pencil drawing: the outlines as strokes that start and end fine, and the \
                        shadows hatched. Burin's own extra.",
                    ),
                );
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("Fineness of the outlines"));
                    ui.add(egui::Slider::new(&mut src.detail, 0.0..=1.0).fixed_decimals(2));
                });
                ui.checkbox(&mut src.hatching, crate::i18n::tr("Hatch the shadows"));
            }
            if let Some(k) = crate::ui::pictured_pills(
                ui,
                &[
                    (Some(crate::ui::Pic::PhotoDarkDeep), crate::i18n::tr("Dark is deep")),
                    (Some(crate::ui::Pic::PhotoLightDeep), crate::i18n::tr("Light is deep")),
                ],
                usize::from(src.light_deep),
            ) {
                src.light_deep = k == 1;
            }
            crate::ui::explain(
                ui,
                if src.light_deep { crate::ui::Pic::PhotoLightDeep } else { crate::ui::Pic::PhotoDarkDeep },
                if src.light_deep {
                    crate::i18n::tr("The light parts are carved deepest: for a carving filled with light paint, or on dark wood.")
                } else {
                    crate::i18n::tr(
                        "The dark parts are carved deepest, so their grooves are widest: the picture shows in the shadows of the grooves.",
                    )
                },
            );
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Contrast"));
                ui.add(egui::Slider::new(&mut src.contrast, 0.3..=3.0).logarithmic(true).fixed_decimals(2));
            });
        });
        if op.photo.as_ref().is_some_and(|p| p.sketch && !p.hatching) {
            return;
        }
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            crate::ui::icon_caps(ui, Icon::Grid, crate::i18n::tr("Lines"));
            let angles = [0.0, 45.0, 90.0];
            let at = angles.iter().position(|a| (op.raster_angle - a).abs() < crate::geom::NEAR).unwrap_or(3);
            if let Some(k) = crate::ui::pictured_pills(
                ui,
                &[
                    (Some(crate::ui::Pic::LinesAcross), crate::i18n::tr("Level")),
                    (Some(crate::ui::Pic::LinesSlanted), crate::i18n::tr("Slanted")),
                    (Some(crate::ui::Pic::LinesUp), crate::i18n::tr("Upright")),
                ],
                at,
            ) {
                op.raster_angle = angles[k];
            }
            labelled(
                ui,
                crate::i18n::tr("Angle"),
                theme::LABEL_ANGLE_ROWS,
                &mut op.raster_angle,
                theme::FIELD_FORM_WIDER,
                crate::i18n::tr("degrees"),
            );
            let sketch = op.photo.as_ref().is_some_and(|p| p.sketch);
            let spacing = if sketch { crate::cam::sketch::spacing_for } else { crate::cam::photo::spacing_for };
            let auto = spacing(op.cut_depth - op.start_depth, op.tool.angle);
            let mut own = op.stepover > 0.0;
            if ui.checkbox(&mut own, crate::i18n::tr("Choose the spacing")).changed() {
                op.stepover = if own { auto } else { 0.0 };
            }
            if own {
                labelled(ui, crate::i18n::tr("Spacing"), theme::LABEL_ANGLE_ROWS, &mut op.stepover, theme::FIELD_FORM_WIDER, unit);
            } else if sketch {
                ui.label(RichText::new(tf!("A hatching line every {} {unit}.", toolpath::trim(auto))).size(11.5).color(theme::MUTED()));
            } else {
                ui.label(
                    RichText::new(tf!("A line every {} {unit}: the deepest grooves just meet.", toolpath::trim(auto)))
                        .size(11.5)
                        .color(theme::MUTED()),
                );
            }
        });
    }
}

pub(super) fn thread_cards(ui: &mut Ui, op: &mut Op, unit: &str) {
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
        labelled(ui, crate::i18n::tr("Pitch"), theme::LABEL_ANGLE_ROWS, &mut op.thread_pitch, theme::FIELD_FORM_WIDER, unit);
        let mut depth = crate::cam::toolpath::thread_depth(op);
        if labelled(ui, crate::i18n::tr("Thread depth"), theme::LABEL_ANGLE_ROWS, &mut depth, theme::FIELD_FORM_WIDER, unit) {
            op.thread_depth = depth.max(0.0);
        }
        ui.horizontal(|ui| {
            ui.label(crate::i18n::tr("Passes"));
            count_box(ui, &mut op.thread_passes, 44.0);
        });
        op.thread_passes = op.thread_passes.max(1);
        ui.checkbox(&mut op.thread_left, crate::i18n::tr("Left-hand thread"));
        let wording = crate::i18n::tr(
            "Each circle is the thread's outside diameter. A hole must be drilled to the \
            inside diameter first. The depth above says how long the thread is. Use a thread mill whose pitch \
            matches.",
        );
        ui.label(RichText::new(wording).size(11.5).color(theme::MUTED()));
    });
}

pub(super) fn texture_cards(ui: &mut Ui, op: &mut Op, unit: &str) {
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        bold(ui, crate::i18n::tr("Texture"));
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
            ui.add(egui::Slider::new(&mut op.tex_variation, 0.0..=0.9).show_value(false));
            ui.label(format!("{:.0} %", op.tex_variation * 100.0));
        });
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
    card(ui, |ui| {
        bold(ui, crate::i18n::tr("Boundary Vector Offset"));
        labelled(ui, "", theme::LABEL_INDENT_4, &mut op.boundary_offset, theme::FIELD_FORM_WIDE, unit);
        note(ui, crate::i18n::tr("With no selection, the texture covers the whole job."));
    });
}

pub(super) fn moulding_cards(ui: &mut Ui, op: &mut Op, unit: &str) {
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
        labelled(ui, crate::i18n::tr("Gap Above Toolpath"), theme::LABEL_GAP_ROWS, &mut op.gap, theme::FIELD_TOOLPATH, unit);
        labelled(ui, crate::i18n::tr("Stepover"), theme::LABEL_GAP_ROWS, &mut op.stepover, theme::FIELD_TOOLPATH, unit);
    });
}

pub(super) fn model_cards(ui: &mut Ui, op: &mut Op, unit: &str) {
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        bold(ui, crate::i18n::tr("Machining Limit Boundary"));
        ui.radio_value(&mut op.boundary, Boundary::Model, crate::i18n::tr("Model Boundary"));
        ui.radio_value(&mut op.boundary, Boundary::Material, crate::i18n::tr("Material Boundary"));
        ui.radio_value(&mut op.boundary, Boundary::Selected, crate::i18n::tr("Selected Vector(s)"));
        labelled(ui, crate::i18n::tr("Boundary"), theme::LABEL_BOUNDARY, &mut op.boundary_offset, theme::FIELD_FORM_WIDE, unit);
    });
    if op.kind == OpKind::Rough3D {
        card(ui, |ui| {
            bold(ui, crate::i18n::tr("Machining Allowance"));
            allowance_box(ui, &mut op.allowance, &mut op.formulas.allowance, crate::ui::AllowanceOn::Model, unit);
        });
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            bold(ui, crate::i18n::tr("Roughing Strategy"));
            ui.horizontal(|ui| {
                ui.radio_value(&mut op.z_level, true, crate::i18n::tr("Z Level"));
                ui.radio_value(&mut op.z_level, false, crate::i18n::tr("3D Raster"));
            });
            if op.z_level {
                let tooltip = crate::i18n::tr(
                    "Each separate area is roughed down to the bottom before the next, \
                    rather than every area at one level before the next level: far fewer moves across the model when \
                    its areas are apart.",
                );
                ui.checkbox(&mut op.depth_first, crate::i18n::tr("Depth first")).on_hover_text(tooltip);
            }
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Raster"));
                ui.radio_value(&mut op.raster_along_x, true, crate::i18n::tr("Along X"));
                ui.radio_value(&mut op.raster_along_x, false, crate::i18n::tr("Along Y"));
            });
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Profile ..."));
                profile_combo(ui, &mut op.profile_pass, "rough_profile");
            });
        });
    } else {
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            bold(ui, crate::i18n::tr("Area Machine Strategy"));
            ui.horizontal(|ui| {
                ui.radio_value(&mut op.raster, false, crate::i18n::tr("Offset"));
                ui.radio_value(&mut op.raster, true, crate::i18n::tr("Raster"));
            });
            ui.horizontal(|ui| {
                ui.label(crate::i18n::tr("Cut Direction"));
                ui.radio_value(&mut op.climb, true, crate::i18n::tr("Climb"));
                ui.radio_value(&mut op.climb, false, crate::i18n::tr("Conventional"));
            });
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
    }
}

/// The picture of each kind of toolpath, in the forms and in the list.
pub(crate) fn op_icon(kind: OpKind) -> Icon {
    match kind {
        OpKind::Profile => Icon::TpProfile,
        OpKind::Pocket => Icon::TpPocket,
        OpKind::Drill => Icon::TpDrill,
        OpKind::Engrave => Icon::TpEngrave,
        OpKind::VCarve => Icon::TpVCarve,
        OpKind::Rough3D => Icon::TpRough,
        OpKind::Finish3D => Icon::TpFinish,
        OpKind::Prism => Icon::TpPrism,
        OpKind::Texture => Icon::TpTexture,
        OpKind::Moulding => Icon::TpMoulding,
        OpKind::Flute => Icon::TpFlute,
        OpKind::Chamfer => Icon::TpChamfer,
        OpKind::Thread => Icon::TpThread,
        OpKind::Photo => Icon::TpPhoto,
    }
}

/// The feed and plunge rates of a tool, per minute or per second as chosen.
pub(super) fn rate_fields(ui: &mut Ui, tool: &mut crate::cam::toolpath::Tool, unit: &str, label_width: f32, field_width: f32) {
    ui.horizontal(|ui| {
        ui.label(crate::i18n::tr("Rates in"));
        ui.radio_value(&mut tool.per_second, false, format!("{unit}/min"));
        ui.radio_value(&mut tool.per_second, true, format!("{unit}/s"));
    });
    let (k, shown_unit) = if tool.per_second { (60.0, format!("{unit}/s")) } else { (1.0, format!("{unit}/min")) };
    for (name, value) in [(crate::i18n::tr("Feed Rate"), &mut tool.feed), (crate::i18n::tr("Plunge Rate"), &mut tool.plunge)] {
        let mut shown = *value / k;
        if labelled(ui, name, label_width, &mut shown, field_width, &shown_unit) {
            *value = shown * k;
        }
    }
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
