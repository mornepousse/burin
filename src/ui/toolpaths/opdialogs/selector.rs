//! The window that picks shapes by kind, size and layer.

use crate::cam::toolpath::{self, VectorFilter};
use crate::project::Doc;
use crate::ui::app::*;
use crate::ui::dialog;
use crate::ui::dialog::FitsTheScreen;
use crate::ui::theme;
use crate::ui::{bold, number, primary};
use egui::{RichText, Ui};

impl ToolpathListState {
    pub(crate) fn open_selector(&mut self, doc: &Doc, op: &toolpath::Op) {
        let metric = doc.job.unit() == "mm";
        let mut f = op.selector.clone().unwrap_or_else(|| VectorFilter {
            diameter: op.tool.dia,
            tolerance: if metric { 0.1 } else { 0.004 },
            ..VectorFilter::default()
        });
        if f.layers.is_empty() {
            f.layers = (0..doc.layers.len()).collect();
        }
        self.selector_dialog = Some(f);
    }
}

impl Machining {
    pub(super) fn selector_window(&mut self, work: &mut Work, ctx: &egui::Context) {
        let Some(mut f) = self.tp_list.selector_dialog.clone() else { return };
        let RightMode::Op { op, .. } = &self.right else {
            self.tp_list.selector_dialog = None;
            return;
        };
        let tool_dia = op.tool.dia;
        let unit = work.doc.job.unit();
        let names: Vec<String> = work.doc.layers.iter().map(|l| l.name.clone()).collect();
        let before = f.clone();
        let mut close = false;
        dialog::modal(crate::i18n::tr("Vector Selector")).show_fitting(ctx, |ui| {
            ui.set_width(470.0);
            ui.label(
                RichText::new(crate::i18n::tr(
                    "Selects shapes by filter. With Associate, the filter is applied again each time the toolpath is calculated.",
                ))
                .size(11.5)
                .color(theme::MUTED()),
            );
            ui.horizontal(|ui| {
                bold(ui, crate::i18n::tr("Selection:"));
                ui.label(match work.selection.shapes.len() {
                    0 => crate::i18n::tr("No objects selected").to_string(),
                    n => tn!(n, "{n} object selected", "{n} objects selected"),
                });
            });
            ui.separator();
            ui.horizontal_top(|ui| {
                kinds_column(ui, &mut f, unit);
                // A separator here would stretch to the window's height and make it grow every frame.
                ui.add_space(10.0);
                layers_column(ui, &mut f, &names);
            });
            ui.separator();
            ui.vertical_centered(|ui| {
                if primary(ui, crate::i18n::tr("Close"), 74.0).clicked() {
                    close = true;
                }
            });
        });
        // The selection follows the filters as they change, once there is one to follow.
        if f != before && (f.open || f.closed) {
            work.selection.shapes = work.doc.vectors.filter_ids(&f, tool_dia, work.doc.sight());
        }
        if close {
            if let RightMode::Op { op, .. } = &mut self.right {
                op.selector = f.associate.then(|| f.clone());
            }
            self.tp_list.selector_dialog = None;
        } else {
            self.tp_list.selector_dialog = Some(f);
        }
    }
}

/// Which kinds of shapes the filter takes: open, closed, circles of a size.
fn kinds_column(ui: &mut Ui, f: &mut VectorFilter, unit: &str) {
    ui.vertical(|ui| {
        ui.set_width(250.0);
        crate::ui::small_caps(ui, crate::i18n::tr("Type of vectors to select ..."));
        ui.checkbox(&mut f.open, crate::i18n::tr("Open Vectors"));
        ui.checkbox(&mut f.closed, crate::i18n::tr("Closed Vectors ..."));
        ui.add_enabled_ui(f.closed, |ui| {
            ui.indent("closed", |ui| {
                ui.radio_value(&mut f.only_circles, false, crate::i18n::tr("All Closed Vectors"));
                ui.radio_value(&mut f.only_circles, true, crate::i18n::tr("Only Circles"));
                ui.add_enabled_ui(f.only_circles, |ui| {
                    ui.indent("circles", |ui| {
                        ui.radio_value(&mut f.circle_match, 0, crate::i18n::tr("Select ALL Circles"));
                        ui.radio_value(&mut f.circle_match, 1, crate::i18n::tr("Select Circles Matching Tool Diameter"));
                        ui.radio_value(&mut f.circle_match, 2, crate::i18n::tr("Select Circles Matching ..."));
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr("Circle Diameter"));
                            number(ui, &mut f.diameter, 54.0);
                            ui.label(unit);
                        });
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr("Tolerance"));
                            number(ui, &mut f.tolerance, 54.0);
                            ui.label(unit);
                        });
                    });
                });
            });
        });
        ui.add_space(4.0);
        ui.checkbox(&mut f.associate, crate::i18n::tr("Associate with toolpath"));
    });
}

/// Which layers the filter looks on.
fn layers_column(ui: &mut Ui, f: &mut VectorFilter, names: &[String]) {
    ui.vertical(|ui| {
        crate::ui::small_caps(ui, crate::i18n::tr("Select vectors on ..."));
        ui.radio_value(&mut f.visible_layers, true, crate::i18n::tr("All visible layers"));
        ui.radio_value(&mut f.visible_layers, false, crate::i18n::tr("Selected layers only"));
        ui.add_enabled_ui(!f.visible_layers, |ui| {
            egui::ScrollArea::vertical().id_salt("selector_layers").max_height(180.0).show(ui, |ui| {
                for (i, name) in names.iter().enumerate() {
                    let mut on = f.layers.contains(&i);
                    if ui.checkbox(&mut on, name.as_str()).changed() {
                        if on {
                            f.layers.push(i);
                        } else {
                            f.layers.retain(|l| *l != i);
                        }
                    }
                }
            });
        });
    });
}
