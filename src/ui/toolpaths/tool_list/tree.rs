//! The left column of the tool list: the tree of groups and tools, and the buttons under it.

use super::group_tree::GroupDrag;
use super::group_tree::GroupTree;
use super::groups::group_paths;
use super::groups::move_group;
use super::GROUP_SEPARATOR;
use crate::cam::toolpath::{self, Tool};
use crate::model3d::relief::ToolKind;
use crate::ui::app::*;
use crate::ui::theme;
use crate::ui::wide;
use egui::{vec2, RichText, Sense, TextEdit, Ui};

impl App {
    /// The tree of the tools on the left, with its buttons.
    pub(super) fn tool_tree_column(&mut self, ui: &mut Ui, tools: &mut Vec<Tool>, chosen: usize, keep_to: Option<&str>) {
        ui.set_width(226.0);
        let material_name = crate::cam::rates::MATERIALS[chosen].name();
        ui.checkbox(&mut self.machining.tool_list.for_material, tf!("Only those set for {}", material_name)).on_hover_text(
            crate::i18n::tr("Lists only the tools with rates of their own for the material being cut (Keep for ... in a tool's form)."),
        );
        egui::Frame::new().fill(theme::INPUT()).corner_radius(5).inner_margin(6).show(ui, |ui| {
            ui.set_width(214.0);
            let mut dropped: Option<(usize, String)> = None;
            let mut moved: Option<(String, String)> = None;
            self.tool_tree(ui, tools, keep_to, &mut dropped, &mut moved);
            if let Some((i, group)) = dropped {
                // With Ctrl (Cmd on a Mac) held, a copy goes there and the tool stays.
                if ui.input(|inp| inp.modifiers.command) {
                    if let Some(mut copy) = tools.get(i).cloned() {
                        copy.group = group;
                        copy.name = tf!("{} (copy)", copy.name);
                        copy.number = tools.iter().map(|t| t.number).max().unwrap_or(0) + 1;
                        tools.push(copy);
                        self.machining.tool_list.index = tools.len() - 1;
                        self.machining.tool_list.group_picked = None;
                    }
                } else if let Some(t) = tools.get_mut(i) {
                    t.group = group;
                    self.machining.tool_list.index = i;
                    self.machining.tool_list.group_picked = None;
                }
            }
            if let Some((group, into)) = moved {
                if let Some(now) = move_group(&mut self.machining.tool_list.groups_edit, tools, &group, &into) {
                    self.machining.tool_list.group_picked = Some(now);
                }
            }
        });
        ui.label(
            RichText::new(crate::i18n::tr("Drag a tool onto a group to move it there; with Ctrl, a copy goes there."))
                .size(11.0)
                .color(theme::MUTED()),
        );
        ui.add_space(2.0);
        self.tool_buttons(ui, tools);
        self.tool_new_group(ui);
        self.tool_import_export(ui, tools);
    }

    /// The folders and tools, each tool a thing to drag; what is dropped on a folder is handed back.
    fn tool_tree(
        &mut self,
        ui: &mut Ui,
        tools: &[Tool],
        keep_to: Option<&str>,
        dropped: &mut Option<(usize, String)>,
        moved: &mut Option<(String, String)>,
    ) {
        egui::ScrollArea::vertical().max_height(380.0).id_salt("tools_tree").show(ui, |ui| {
            // The user's own groups first, each a folder tools and groups can be dragged onto,
            // with groups inside groups (types 11 and 12).
            let groups = group_paths(&self.machining.tool_list.groups_edit, tools);
            let mut tree = GroupTree {
                tools,
                groups: &groups,
                index: &mut self.machining.tool_list.index,
                picked: &mut self.machining.tool_list.group_picked,
                dropped,
                moved,
                material: keep_to,
            };
            for top in groups.iter().filter(|g| !g.contains(GROUP_SEPARATOR)) {
                tree.show(ui, top);
            }
            for (metric, group) in [(false, crate::i18n::tr("Imperial Tools")), (true, crate::i18n::tr("Metric Tools"))] {
                let shown =
                    egui::CollapsingHeader::new(group).default_open(true).show(ui, |ui| self.unit_tools(ui, tools, keep_to, metric));
                // Dropped back on the units' folder, a tool leaves its group, and a group goes to the top.
                if let Some(i) = shown.header_response.dnd_release_payload::<usize>() {
                    *dropped = Some((*i, String::new()));
                }
                if let Some(g) = shown.header_response.dnd_release_payload::<GroupDrag>() {
                    *moved = Some((g.0.clone(), String::new()));
                }
            }
        });
    }

    /// The tools of one unit that are in no group, a folder for each kind.
    fn unit_tools(&mut self, ui: &mut Ui, tools: &[Tool], keep_to: Option<&str>, metric: bool) {
        for (kind, name) in [
            (ToolKind::EndMill, crate::i18n::tr("End Mills")),
            (ToolKind::BallNose, crate::i18n::tr("Ball Nose")),
            (ToolKind::VBit, crate::i18n::tr("V-Bits")),
            (ToolKind::Engraving, crate::i18n::tr("Engraving")),
            (ToolKind::Drill, crate::i18n::tr("Drills")),
        ] {
            let ids: Vec<usize> = (0..tools.len())
                .filter(|i| {
                    tools[*i].metric == metric && tools[*i].kind == kind && tools[*i].group.is_empty() && listed(&tools[*i], keep_to)
                })
                .collect();
            if ids.is_empty() {
                continue;
            }
            egui::CollapsingHeader::new(name)
                .id_salt((metric, name))
                .default_open(kind == ToolKind::EndMill || kind == ToolKind::BallNose)
                .show(ui, |ui| {
                    for i in ids {
                        let r = ui
                            .selectable_label(
                                self.machining.tool_list.index == i && self.machining.tool_list.group_picked.is_none(),
                                tools[i].name.as_str(),
                            )
                            .interact(Sense::click_and_drag());
                        r.dnd_set_drag_payload(i);
                        if r.clicked() {
                            self.machining.tool_list.index = i;
                            self.machining.tool_list.group_picked = None;
                        }
                    }
                });
        }
    }

    /// New, Copy and Delete.
    fn tool_buttons(&mut self, ui: &mut Ui, tools: &mut Vec<Tool>) {
        ui.horizontal(|ui| {
            if wide(ui, crate::i18n::tr("New ..."), 68.0).clicked() {
                let mut t = toolpath::default_tools().remove(1);
                t.name = crate::i18n::tr("New Tool").into();
                t.number = tools.iter().map(|t| t.number).max().unwrap_or(0) + 1;
                // With a group chosen, the new tool goes straight into it.
                t.group = self.machining.tool_list.group_picked.clone().unwrap_or_default();
                tools.push(t);
                self.machining.tool_list.index = tools.len() - 1;
            }
            if wide(ui, crate::i18n::tr("Copy ..."), 68.0).clicked() {
                if let Some(mut t) = tools.get(self.machining.tool_list.index).cloned() {
                    t.name += crate::i18n::tr(" copy");
                    t.number = tools.iter().map(|t| t.number).max().unwrap_or(0) + 1;
                    tools.push(t);
                    self.machining.tool_list.index = tools.len() - 1;
                }
            }
            if ui.add_enabled(tools.len() > 1, egui::Button::new(crate::i18n::tr("Delete")).min_size(vec2(68.0, 20.0))).clicked() {
                tools.remove(self.machining.tool_list.index);
                self.machining.tool_list.index = self.machining.tool_list.index.min(tools.len() - 1);
            }
        });
    }

    /// New Group: a name, then Apply makes the group, which tools are dragged onto.
    fn tool_new_group(&mut self, ui: &mut Ui) {
        match self.machining.tool_list.new_group.take() {
            None => {
                if wide(ui, crate::i18n::tr("New Group"), 216.0).clicked() {
                    self.machining.tool_list.new_group = Some(crate::i18n::tr("New Group").into());
                }
            }
            Some(mut name) => {
                let mut keep = true;
                ui.horizontal(|ui| {
                    ui.add(TextEdit::singleline(&mut name).desired_width(120.0));
                    if ui.add_enabled(!name.trim().is_empty(), egui::Button::new(crate::i18n::tr("Apply"))).clicked() {
                        // An empty group; tools are dragged onto it. With a group chosen, it goes inside that one.
                        let name = name.trim().replace(GROUP_SEPARATOR, "-");
                        let name = match &self.machining.tool_list.group_picked {
                            Some(parent) => format!("{parent}{GROUP_SEPARATOR}{name}"),
                            None => name,
                        };
                        if !self.machining.tool_list.groups_edit.contains(&name) {
                            self.machining.tool_list.groups_edit.push(name);
                        }
                        keep = false;
                    }
                    if ui.button(crate::i18n::tr("Cancel")).clicked() {
                        keep = false;
                    }
                });
                if keep {
                    self.machining.tool_list.new_group = Some(name);
                }
            }
        }
    }

    /// Tool lists read from a file and written to one.
    fn tool_import_export(&mut self, ui: &mut Ui, tools: &mut Vec<Tool>) {
        ui.horizontal(|ui| {
            if wide(ui, crate::i18n::tr("Import ..."), 106.0).clicked() {
                if let Some(path) = crate::platform::FileDialog::new().add_filter(crate::i18n::tr("Tool list"), &["json"]).pick_file() {
                    match crate::platform::read_to_string(&path).ok().and_then(|t| serde_json::from_str::<Vec<Tool>>(&t).ok()) {
                        Some(more) => tools.extend(more),
                        None => self.work.notices.message = Some(tf!("{} is not a tool list.", path.display())),
                    }
                }
            }
            if wide(ui, crate::i18n::tr("Export ..."), 106.0).clicked() {
                if let Some(path) = crate::platform::FileDialog::new()
                    .add_filter(crate::i18n::tr("Tool list"), &["json"])
                    .set_file_name("tools.json")
                    .save_file()
                {
                    if let Ok(text) = serde_json::to_string_pretty(&tools) {
                        if let Err(e) = crate::platform::write(&path, text) {
                            self.work.notices.message = Some(tf!("Could not write {}: {e}", path.display()));
                        }
                    }
                }
            }
        });
    }
}

/// Whether a tool is listed: with a material to keep to, only one with its own rates for it.
pub(super) fn listed(tool: &Tool, material: Option<&str>) -> bool {
    material.is_none_or(|m| tool.for_materials.iter().any(|r| r.material == m))
}
