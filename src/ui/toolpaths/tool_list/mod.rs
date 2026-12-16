//! The tool list window: the tree of tools and groups, the tool form, and the pure group helpers.

use crate::cam::rates::MATERIALS;
use crate::cam::toolpath::{OpKind, Tool};
use crate::project::{Doc, GROUP_SEPARATOR};
use crate::ui::app::*;
use crate::ui::dialog::FitsTheScreen;
use crate::ui::settings_io::remember_tools;
use crate::ui::toolpaths::op_cards::{vcarve_can_use, vcarve_clearing_can_use};
use crate::ui::wide;
use egui::{vec2, Ui};
use tool_form::tool_form;

mod group_tree;
mod import;
mod tool_form;
mod tree;

#[cfg(test)]
#[cfg(test)]
pub(crate) use tool_form::web_links;

impl ToolListState {
    /// How many toolpaths use the row with this number.
    pub(super) fn used_by(&self, id: u64) -> usize {
        self.in_use.iter().find(|(i, _)| *i == id && id != 0).map_or(0, |(_, n)| *n)
    }

    pub(crate) fn open_tool_list(&mut self, doc: &Doc, target: Option<u8>) {
        self.edit = Some(doc.tools.clone());
        self.in_use = doc.tools.iter().map(|t| (t.id, doc.toolpaths_using(t.id))).collect();
        self.groups_edit.clone_from(&doc.tool_groups);
        self.group_picked = None;
        self.target = target;
        self.open = true;
    }

    /// Takes the edited list into the job, or drops it.
    fn tool_list_finish(&mut self, doc: &mut Doc, tools: Vec<Tool>, close: Option<bool>) {
        match close {
            Some(true) => {
                if let (Some(target), Some(t)) = (self.target, tools.get(self.index)) {
                    self.picked = Some((target, t.clone()));
                }
                doc.tools = tools;
                doc.tool_groups = std::mem::take(&mut self.groups_edit);
                // Kept for this computer too: new jobs start with this list.
                remember_tools(doc);
                self.edit = None;
                self.open = false;
            }
            Some(false) => {
                self.edit = None;
                self.open = false;
            }
            None => self.edit = Some(tools),
        }
    }
}

impl Machining {
    pub(crate) fn tool_list(&mut self, work: &mut Work, ctx: &egui::Context) {
        let Some(mut tools) = self.tool_list.edit.clone() else { return };
        // The material being cut, the job's: chosen in the tool's form, kept with the job.
        let mut chosen = job_material_index(&work.doc);
        let chosen_before = chosen;
        // The CNC machine in use, whose own rates a tool may keep.
        let machine: Option<String> = self.machine_files.machines.in_use().map(|m| m.name.clone());
        // Only the tools set for the job's material, when asked.
        let keep_to: Option<String> = self.tool_list.for_material.then(|| MATERIALS[chosen].key().to_string());
        let mut close: Option<bool> = None;
        let mut open = true;
        self.tool_list.index = self.tool_list.index.min(tools.len().saturating_sub(1));
        egui::Window::new(crate::i18n::tr("Tool List"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show_fitting(ctx, |ui| {
                ui.allocate_ui(vec2(600.0, 470.0), |ui| {
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| self.tool_list.tool_tree_column(&mut work.notices, ui, &mut tools, chosen, keep_to.as_deref()));
                        ui.add_space(10.0);
                        ui.vertical(|ui| tool_form_column(&self.tool_list, ui, &mut tools, &mut chosen, machine.as_deref()));
                    })
                });
                ui.separator();
                close = self.tool_footer(ui, &tools);
            });
        if !open {
            close = Some(false);
        }
        if chosen != chosen_before {
            take_material_change(work, &mut tools, chosen, machine.as_deref());
        }
        self.tool_list.tool_list_finish(&mut work.doc, tools, close);
    }

    /// The Cancel and OK buttons. Says how the window is to close, if it is.
    fn tool_footer(&self, ui: &mut Ui, tools: &[Tool]) -> Option<bool> {
        let mut close = None;
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if wide(ui, crate::i18n::tr("Cancel"), 74.0).clicked() {
                close = Some(false);
            }
            let label = if self.tool_list.target.is_some() { crate::i18n::tr("Use This Tool") } else { "OK" };
            // A V-Carve's carving tool can't be an end mill or a drill
            // (seen by the person). Its clearing tool can.
            let vcarve = matches!(&self.right, RightMode::Op { op, .. } if op.kind == OpKind::VCarve);
            let kind = tools.get(self.tool_list.index).map(|t| t.kind);
            let refused = match (vcarve, self.tool_list.target, kind) {
                (true, Some(0), Some(k)) => !vcarve_can_use(k),
                (true, Some(_), Some(k)) => !vcarve_clearing_can_use(k),
                _ => false,
            };
            let r = ui.add_enabled_ui(!refused, |ui| wide(ui, label, 92.0)).inner;
            if refused && self.tool_list.target == Some(0) {
                let tooltip = crate::i18n::tr(
                    "A V-Carve carves with a V-bit, a ball nose or an engraving tool: an end \
                mill or a drill can't be its carving tool.",
                );
                r.on_disabled_hover_text(tooltip);
            } else if refused {
                let tooltip = crate::i18n::tr(
                    "A V-Carve clears its flat areas with an end mill, a ball nose or an \
                engraving tool: a V-bit or a drill can't be its clearing tool.",
                );
                r.on_disabled_hover_text(tooltip);
            } else if r.clicked() {
                close = Some(true);
            }
        });
        close
    }
}

/// The position in `MATERIALS` of the material the job cuts, the first when it has none.
fn job_material_index(doc: &Doc) -> usize {
    doc.cut_material
        .as_deref()
        .and_then(crate::cam::rates::Material::from_key)
        .and_then(|m| MATERIALS.iter().position(|x| *x == m))
        .unwrap_or(0)
}

/// The right column: how many toolpaths use the picked tool, then its form.
fn tool_form_column(list: &ToolListState, ui: &mut Ui, tools: &mut [Tool], chosen: &mut usize, machine: Option<&str>) {
    ui.set_width(350.0);
    let Some(t) = tools.get_mut(list.index) else { return };
    // One tool for all of them: a change here is a change in each.
    let used = list.used_by(t.id);
    if used > 0 {
        ui.label(
            egui::RichText::new(tn!(
                used,
                "Used by {} toolpath: a change here changes it, and it is worked out again.",
                "Used by {} toolpaths: a change here changes them all, and they are worked out again.",
                used
            ))
            .color(crate::ui::theme::MUTED()),
        );
    }
    tool_form(ui, t, chosen, machine);
}

/// A new material chosen in the form: the job keeps it, and every row takes the rates kept for it.
fn take_material_change(work: &mut Work, tools: &mut [Tool], chosen: usize, machine: Option<&str>) {
    work.doc.cut_material = Some(MATERIALS[chosen].key().to_string());
    work.dirty = true;
    // Every row with rates kept for this material takes them, not only the one shown:
    // with OK, the toolpaths using them are worked out again.
    let material = MATERIALS[chosen];
    let took = crate::cam::rates::use_for_all(tools, material, machine);
    if took > 0 {
        work.notices.status = tn!(took, "{} tool takes its rates for {}.", "{} tools take their rates for {}.", took, material.name());
    }
}
