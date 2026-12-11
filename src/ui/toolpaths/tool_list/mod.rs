//! The tool list window: the tree of tools and groups, the tool form, and the pure group helpers.

use crate::cam::toolpath::{OpKind, Tool};
use crate::ui::app::*;
use crate::ui::toolpaths::op_cards::{vcarve_can_use, vcarve_clearing_can_use};
use crate::ui::wide;
use egui::{vec2, Ui};
use tool_form::tool_form;

mod group_tree;
mod groups;
mod tool_form;
mod tree;

#[cfg(test)]
pub(crate) use groups::{group_paths, move_group};
#[cfg(test)]
pub(crate) use tool_form::web_links;

/// Between a group and the group it's in, in a tool's group: `Roughing/Big` is Big inside Roughing.
const GROUP_SEPARATOR: char = '/';

impl App {
    pub(crate) fn open_tool_list(&mut self, target: Option<u8>) {
        self.machining.tool_list.edit = Some(self.work.doc.tools.clone());
        self.machining.tool_list.groups_edit = self.work.doc.tool_groups.clone();
        self.machining.tool_list.group_picked = None;
        self.machining.tool_list.target = target;
        self.machining.tool_list.open = true;
    }

    pub(crate) fn tool_list(&mut self, ctx: &egui::Context) {
        let Some(mut tools) = self.machining.tool_list.edit.clone() else { return };
        // The material being cut, the job's: chosen in the tool's form, kept with the job.
        let mut chosen = self
            .work
            .doc
            .cut_material
            .as_deref()
            .and_then(crate::cam::rates::Material::from_key)
            .and_then(|m| crate::cam::rates::MATERIALS.iter().position(|x| *x == m))
            .unwrap_or(0);
        let chosen_before = chosen;
        // The CNC machine in use, whose own rates a tool may keep.
        let machine: Option<String> = self.machining.machines.in_use().map(|m| m.name.clone());
        // Only the tools set for the job's material, when asked.
        let keep_to: Option<String> = self.machining.tool_list.for_material.then(|| crate::cam::rates::MATERIALS[chosen].key().to_string());
        let mut close: Option<bool> = None;
        let mut open = true;
        self.machining.tool_list.index = self.machining.tool_list.index.min(tools.len().saturating_sub(1));
        egui::Window::new(crate::i18n::tr("Tool List"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.allocate_ui(vec2(600.0, 470.0), |ui| {
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| self.tool_tree_column(ui, &mut tools, chosen, keep_to.as_deref()));
                        ui.add_space(10.0);
                        ui.vertical(|ui| {
                            ui.set_width(350.0);
                            let Some(t) = tools.get_mut(self.machining.tool_list.index) else { return };
                            tool_form(ui, t, &mut chosen, machine.as_deref());
                        });
                    })
                });
                ui.separator();
                close = self.tool_footer(ui, &tools);
            });
        if !open {
            close = Some(false);
        }
        if chosen != chosen_before {
            self.work.doc.cut_material = Some(crate::cam::rates::MATERIALS[chosen].key().to_string());
            self.work.dirty = true;
        }
        self.tool_list_finish(tools, close);
    }

    /// The Cancel and OK buttons. Says how the window is to close, if it is.
    fn tool_footer(&mut self, ui: &mut Ui, tools: &[Tool]) -> Option<bool> {
        let mut close = None;
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if wide(ui, crate::i18n::tr("Cancel"), 74.0).clicked() {
                close = Some(false);
            }
            let label = if self.machining.tool_list.target.is_some() { crate::i18n::tr("Use This Tool") } else { "OK" };
            // A V-Carve's carving tool can't be an end mill or a drill
            // (seen by the person). Its clearing tool can.
            let vcarve = matches!(&self.machining.right, RightMode::Op { op, .. } if op.kind == OpKind::VCarve);
            let kind = tools.get(self.machining.tool_list.index).map(|t| t.kind);
            let refused = match (vcarve, self.machining.tool_list.target, kind) {
                (true, Some(0), Some(k)) => !vcarve_can_use(k),
                (true, Some(_), Some(k)) => !vcarve_clearing_can_use(k),
                _ => false,
            };
            let r = ui.add_enabled_ui(!refused, |ui| wide(ui, label, 92.0)).inner;
            if refused && self.machining.tool_list.target == Some(0) {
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

    /// Takes the edited list into the job, or drops it.
    fn tool_list_finish(&mut self, tools: Vec<Tool>, close: Option<bool>) {
        match close {
            Some(true) => {
                if let (Some(target), Some(t)) = (self.machining.tool_list.target, tools.get(self.machining.tool_list.index)) {
                    self.machining.tool_list.picked = Some((target, t.clone()));
                }
                self.work.doc.tools = tools;
                self.work.doc.tool_groups = std::mem::take(&mut self.machining.tool_list.groups_edit);
                // Kept for this computer too: new jobs start with this list.
                self.remember_tools();
                self.machining.tool_list.edit = None;
                self.machining.tool_list.open = false;
            }
            Some(false) => {
                self.machining.tool_list.edit = None;
                self.machining.tool_list.open = false;
            }
            None => self.machining.tool_list.edit = Some(tools),
        }
    }
}
