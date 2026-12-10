//! The depth card of the toolpath form: from where the cut starts and how far down it goes, for each kind of cut.

use crate::cam::toolpath::{self, Op, OpKind};
use crate::ui::app::*;
use crate::ui::icons::Icon;
use crate::ui::panels::note;
use crate::ui::theme;
use crate::ui::{bold, card, labelled, labelled_formula, wide};
use egui::{RichText, Ui};

impl App {
    pub(super) fn op_depths(&mut self, ui: &mut Ui, op: &mut Op, unit: &str) {
        match op.kind {
            OpKind::Profile | OpKind::Pocket | OpKind::Drill | OpKind::Thread | OpKind::Photo => {
                // From where to where, on one line.
                card(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    crate::ui::icon_caps(ui, Icon::Measure, crate::i18n::tr("Depth"));
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.label(crate::i18n::tr("from"));
                        crate::ui::number_formula(ui, &mut op.start_depth, &mut op.formulas.start_depth, 46.0);
                        ui.label(crate::i18n::tr("down to"));
                        crate::ui::number_formula(ui, &mut op.cut_depth, &mut op.formulas.cut_depth, 46.0);
                        ui.label(unit);
                    });
                });
            }
            OpKind::VCarve => {
                card(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    crate::ui::icon_caps(ui, Icon::Measure, crate::i18n::tr("Depth"));
                    labelled_formula(
                        ui,
                        crate::i18n::tr("Start depth"),
                        theme::LABEL_DEPTH_ROWS,
                        &mut op.start_depth,
                        &mut op.formulas.start_depth,
                        theme::FIELD_TOOLPATH,
                        unit,
                    );
                    let mut flat = op.flat_depth > 0.0;
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut flat, crate::i18n::tr("Flat depth")).changed() {
                            op.flat_depth = if flat { self.doc.job.thickness * 0.2 } else { 0.0 };
                            op.formulas.flat_depth.clear();
                            if !flat {
                                op.clearance_tool = None;
                            }
                        }
                        ui.add_space(theme::GAP_GROUP);
                        ui.add_enabled_ui(flat, |ui| {
                            if flat {
                                crate::ui::number_formula(ui, &mut op.flat_depth, &mut op.formulas.flat_depth, 50.0);
                            } else {
                                ui.label(RichText::new(crate::i18n::tr("None")).color(theme::FAINT()));
                            }
                            ui.label(unit);
                        });
                    });
                });
            }
            OpKind::Prism => {
                card(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    crate::ui::icon_caps(ui, Icon::Measure, crate::i18n::tr("Depth"));
                    labelled_formula(
                        ui,
                        crate::i18n::tr("Start depth"),
                        theme::LABEL_DEPTH_ROWS,
                        &mut op.start_depth,
                        &mut op.formulas.start_depth,
                        theme::FIELD_TOOLPATH,
                        unit,
                    );
                    labelled_formula(
                        ui,
                        crate::i18n::tr("Prism Depth"),
                        theme::LABEL_DEPTH_ROWS,
                        &mut op.cut_depth,
                        &mut op.formulas.cut_depth,
                        theme::FIELD_TOOLPATH,
                        unit,
                    );
                    ui.vertical_centered(|ui| {
                        if wide(ui, crate::i18n::tr("Set Depth for Full Prism"), 170.0).clicked() {
                            let half = (op.tool.angle.to_radians() / 2.0).tan().max(1e-3);
                            let widest = toolpath::widest_inside(&self.selected_paths());
                            if widest > 0.0 {
                                op.cut_depth = widest / half;
                            } else {
                                self.status = crate::i18n::tr("Select the closed shapes first.").into();
                            }
                        }
                    });
                });
            }
            OpKind::Texture => {
                card(ui, |ui| {
                    labelled_formula(
                        ui,
                        crate::i18n::tr("Start Depth"),
                        theme::LABEL_TEXTURE_ROWS,
                        &mut op.start_depth,
                        &mut op.formulas.start_depth,
                        theme::FIELD_FORM_WIDE,
                        unit,
                    );
                });
            }
            OpKind::Flute => {
                card(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    crate::ui::icon_caps(ui, Icon::Measure, crate::i18n::tr("Depth"));
                    labelled_formula(
                        ui,
                        crate::i18n::tr("Start depth"),
                        theme::LABEL_DEPTH_ROWS,
                        &mut op.start_depth,
                        &mut op.formulas.start_depth,
                        theme::FIELD_TOOLPATH,
                        unit,
                    );
                    labelled_formula(
                        ui,
                        crate::i18n::tr("Flute depth"),
                        theme::LABEL_DEPTH_ROWS,
                        &mut op.cut_depth,
                        &mut op.formulas.cut_depth,
                        theme::FIELD_TOOLPATH,
                        unit,
                    );
                });
            }
            OpKind::Chamfer => {
                card(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    bold(ui, crate::i18n::tr("Chamfer"));
                    labelled_formula(
                        ui,
                        crate::i18n::tr("Start depth"),
                        theme::LABEL_DEPTH_ROWS,
                        &mut op.start_depth,
                        &mut op.formulas.start_depth,
                        theme::FIELD_TOOLPATH,
                        unit,
                    );
                    labelled(
                        ui,
                        crate::i18n::tr("Chamfer width"),
                        theme::LABEL_DEPTH_ROWS,
                        &mut op.chamfer_width,
                        theme::FIELD_TOOLPATH,
                        unit,
                    );
                    note(ui, &tf!("Cut depth: {} {unit}", toolpath::trim(toolpath::chamfer_depth(op))));
                    note(ui, crate::i18n::tr("The tip of the V-bit follows the line."));
                });
            }
            _ => {}
        }
    }
}
