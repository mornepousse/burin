//! The cards of a photo carved in lines or dots: the picture and how it is turned into cuts.

use crate::cam::photo::PhotoSource;
use crate::cam::toolpath::{self, Op};
use crate::ui::app::*;
use crate::ui::drawing::bitmap;
use crate::ui::drawing::bitmap::PicturesState;
use crate::ui::files::importing::PICTURES;
use crate::ui::icons::Icon;
use crate::ui::toolpaths::op_cards::photo_diagrams::groove_diagram;
use crate::ui::{card, framed_group, labelled, theme};
use egui::{RichText, Ui};

impl PicturesState {
    /// Photo V-carve: placing a picture on the job, and choosing which of those placed is carved.
    fn photo_picture(&mut self, work: &mut Work, layout: &mut WindowLayout, ui: &mut Ui, op: &mut Op) {
        // A picture to carve, placed on the job like one to trace.
        let place = crate::ui::worded_button(
            ui,
            true,
            Icon::ReliefPicture,
            if work.doc.bitmaps.is_empty() { crate::i18n::tr("Place a picture...") } else { crate::i18n::tr("Place another picture...") },
        );
        if place.clicked() {
            if let Some(path) = crate::platform::FileDialog::new().add_filter(crate::i18n::tr("Picture"), &PICTURES).pick_file() {
                match self.import_bitmap(work, layout, &path) {
                    Ok(()) => {
                        let kept = op.photo.clone();
                        let placed = work.doc.bitmaps.len() - 1;
                        op.photo = self.photo_source(work, placed).map(|mut p| {
                            if let Some(k) = kept {
                                p.keep_look_of(&k);
                            }
                            p
                        });
                    }
                    Err(e) => work.notices.message = Some(e),
                }
            }
        }
        if work.doc.bitmaps.is_empty() {
            return;
        }
        let chosen = op.photo.as_ref().and_then(|p| work.doc.bitmaps.iter().position(|b| b.file == p.file));
        let shown = chosen.map_or_else(|| crate::i18n::tr("Choose...").to_string(), |i| work.doc.bitmaps[i].name.clone());
        let mut pick = None;
        egui::ComboBox::from_id_salt("photo-picture").selected_text(shown).width(ui.available_width() - 8.0).show_ui(ui, |ui| {
            for (i, b) in work.doc.bitmaps.iter().enumerate() {
                if ui.selectable_label(chosen == Some(i), &b.name).clicked() {
                    pick = Some(i);
                }
            }
        });
        if let Some(i) = pick {
            let kept = op.photo.clone();
            op.photo = self.photo_source(work, i).map(|mut p| {
                if let Some(k) = kept {
                    p.keep_look_of(&k);
                }
                p
            });
        }
    }

    /// Photo V-carve: which picture, which parts go deep, the lines' direction and spacing.
    pub(in crate::ui::toolpaths) fn photo_cards(
        &mut self,
        work: &mut Work,
        layout: &mut WindowLayout,
        ui: &mut Ui,
        op: &mut Op,
        unit: &str,
    ) {
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            crate::ui::icon_caps(ui, Icon::TpPhoto, crate::i18n::tr("Picture"));
            self.photo_source_choice(work, ui, op);
            if !op.photo.as_ref().is_some_and(|p| p.from_model) {
                self.photo_picture(work, layout, ui, op);
            }
            let Some(src) = op.photo.as_mut() else { return };
            photo_look(ui, src, unit);
        });
        if op.photo.as_ref().is_some_and(|p| p.sketch && !p.hatching) {
            return;
        }
        photo_lines_card(ui, op, unit);
    }

    /// A picture or the 3D model, when there is a model to choose.
    fn photo_source_choice(&mut self, work: &mut Work, ui: &mut Ui, op: &mut Op) {
        let from_model = op.photo.as_ref().is_some_and(|p| p.from_model);
        if from_model || !work.doc.components.is_empty() {
            if let Some(k) = crate::ui::pictured_pills(
                ui,
                &[
                    (Some(crate::ui::Pic::SourcePicture), crate::i18n::tr("A picture")),
                    (Some(crate::ui::Pic::SourceModel), crate::i18n::tr("The 3D model")),
                ],
                usize::from(from_model),
            ) {
                let kept = op.photo.take().unwrap_or_default();
                let mut source = if k == 1 { Some(bitmap::photo_of_model(&work.doc)) } else { self.photo_source(work, self.active) };
                if let Some(p) = &mut source {
                    p.keep_look_of(&kept);
                }
                op.photo = source;
            }
        }
    }
}

/// How the picture is turned into cuts: lines or a pencil drawing, which parts go deep, the contrast.
fn photo_look(ui: &mut Ui, src: &mut PhotoSource, unit: &str) {
    let sits = if src.from_model {
        crate::i18n::tr("The whole model seen from above, lit from the top left. Chosen shapes keep the carving inside them.").to_string()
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
        framed_group(ui, |ui| sketch_fields(ui, src));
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
    let slider = egui::Slider::new(&mut src.contrast, 0.3..=3.0).logarithmic(true).fixed_decimals(2);
    crate::ui::named_slider(ui, crate::i18n::tr("Contrast"), slider);
}

/// A pencil drawing: how fine its outlines are, and whether the shadows are hatched.
fn sketch_fields(ui: &mut Ui, src: &mut PhotoSource) {
    if src.sketch {
        crate::ui::explain(
            ui,
            crate::ui::Pic::PhotoSketch,
            crate::i18n::tr(
                "Like a pencil drawing: the outlines as strokes that start and end fine, and the \
                shadows hatched. Burin's own extra.",
            ),
        );
        let slider = egui::Slider::new(&mut src.detail, 0.0..=1.0).fixed_decimals(2);
        crate::ui::named_slider(ui, crate::i18n::tr("Fineness of the outlines"), slider);
        ui.checkbox(&mut src.hatching, crate::i18n::tr("Hatch the shadows"));
    }
}

/// The lines of the carving: their direction and how far apart they are.
fn photo_lines_card(ui: &mut Ui, op: &mut Op, unit: &str) {
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        crate::ui::icon_caps(ui, Icon::Grid, crate::i18n::tr("Lines"));
        framed_group(ui, |ui| {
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
        });
        let sketch = op.photo.as_ref().is_some_and(|p| p.sketch);
        let spacing = if sketch { crate::cam::sketch::spacing_for } else { crate::cam::photo::spacing_for };
        let depth = op.cut_depth - op.start_depth;
        let auto = spacing(depth, op.tool.angle);
        let mut own = op.stepover > 0.0;
        framed_group(ui, |ui| {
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
        // Always drawn, with the spacing as it would be worked out when none is typed.
        groove_diagram(ui, depth, op.tool.angle, if op.stepover > 0.0 { op.stepover } else { auto }, unit);
    });
}
