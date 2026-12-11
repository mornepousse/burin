//! The tool card of the toolpath form: the tool chosen, its passes, and its numbers adjusted in place.

use crate::cam::toolpath::{self, Op, OpKind, Tool};
use crate::model3d::relief::ToolKind;
use crate::project::Doc;
use crate::ui::app::*;
use crate::ui::icons::Icon;
use crate::ui::theme;
use crate::ui::toolpaths::op_cards::rate_fields;
use crate::ui::{card, labelled, labelled_formula};
use egui::{RichText, Ui};

impl Machining {
    pub(super) fn op_tool(&mut self, doc: &Doc, ui: &mut Ui, op: &mut Op, unit: &str) {
        card(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            let (select, edit) = tool_card(ui, &op.tool);
            // The machine in use says when this tool's rates are past it, as the checks will.
            if let Some(m) = self.machine_files.machines.in_use() {
                for said in crate::project::tool_fits(m, &op.tool) {
                    ui.label(RichText::new(said).size(11.5).color(theme::WARNING));
                }
            }
            if select {
                self.tool_list.open_tool_list(doc, Some(0));
            }
            if edit {
                self.tp_list.edit_passes = !self.tp_list.edit_passes;
            }
            self.tp_list.passes_line(ui, op);
            if self.tp_list.edit_passes {
                tool_numbers(ui, op, unit);
            }
            if op.kind == OpKind::Engrave {
                ui.separator();
                labelled_formula(
                    ui,
                    crate::i18n::tr("Depth / Pressure"),
                    theme::LABEL_DEPTH_PRESSURE,
                    &mut op.cut_depth,
                    &mut op.formulas.cut_depth,
                    theme::FIELD_TOOLPATH,
                    unit,
                );
            }
        });
    }
}

impl ToolpathListState {
    /// How many passes the cut takes, and the button that opens their window.
    fn passes_line(&mut self, ui: &mut Ui, op: &mut Op) {
        if matches!(op.kind, OpKind::Profile | OpKind::Pocket | OpKind::Rough3D) {
            let passes = toolpath::pass_list(op).len();
            ui.horizontal_wrapped(|ui| {
                let said = if op.kind == OpKind::Rough3D {
                    crate::i18n::tr("Passes chosen as it goes").to_string()
                } else if passes == 1 {
                    crate::i18n::tr("In one pass").to_string()
                } else {
                    tf!("In {passes} passes")
                };
                ui.label(RichText::new(said).color(theme::MUTED()));
                if crate::ui::worded_button(ui, true, Icon::TpRough, crate::i18n::tr("Change passes...")).clicked() {
                    self.open_passes(op);
                }
            });
        }
    }
}

/// The tool in a small rounded box of its own, with buttons to change it or adjust it there.
fn tool_card(ui: &mut Ui, tool: &Tool) -> (bool, bool) {
    let mut result = (false, false);
    crate::ui::icon_caps(ui, Icon::Tools, crate::i18n::tr("Tool"));
    egui::Frame::new().fill(theme::INPUT()).corner_radius(8).inner_margin(egui::Margin::symmetric(8, 5)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.add(egui::Label::new(RichText::new(tool.label()).strong()).truncate());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            result.0 = crate::ui::worded_button(ui, true, Icon::Tools, crate::i18n::tr("Change...")).clicked();
            result.1 = crate::ui::worded_button(ui, true, Icon::Edit, crate::i18n::tr("Adjust")).clicked();
        });
    });
    result
}

/// The tool's numbers adjusted for this toolpath only.
fn tool_numbers(ui: &mut Ui, op: &mut Op, unit: &str) {
    ui.separator();
    labelled(ui, crate::i18n::tr("Pass depth"), theme::LABEL_TOOL_ROWS, &mut op.tool.pass_depth, theme::FIELD_TOOLPATH, unit);
    labelled(ui, crate::i18n::tr("Diameter"), theme::LABEL_TOOL_ROWS, &mut op.tool.dia, theme::FIELD_TOOLPATH, unit);
    if matches!(op.tool.kind, ToolKind::VBit | ToolKind::Engraving) {
        labelled(
            ui,
            crate::i18n::tr("Angle"),
            theme::LABEL_TOOL_ROWS,
            &mut op.tool.angle,
            theme::FIELD_TOOLPATH,
            crate::i18n::tr("degrees"),
        );
    }
    let mut percent = op.tool.stepover * 100.0;
    if labelled(ui, crate::i18n::tr("Stepover"), theme::LABEL_TOOL_ROWS, &mut percent, theme::FIELD_TOOLPATH, "%") {
        op.tool.stepover = (percent / 100.0).clamp(0.01, 1.0);
    }
    rate_fields(ui, &mut op.tool, unit, theme::LABEL_TOOL_ROWS, theme::FIELD_TOOLPATH);
    labelled(ui, crate::i18n::tr("Spindle"), theme::LABEL_TOOL_ROWS, &mut op.tool.rpm, theme::FIELD_TOOLPATH, crate::i18n::tr("rpm"));
}
