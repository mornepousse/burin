//! The tool list window: the tree of tools and groups, the tool form, and the pure group helpers.

use crate::cam::toolpath::{self, OpKind, Tool};
use crate::model3d::relief::ToolKind;
use crate::ui::app::*;
use crate::ui::icons::Icon;
use crate::ui::theme;
use crate::ui::toolpaths::op_cards::{rate_fields, vcarve_can_use, vcarve_clearing_can_use};
use crate::ui::{bold, count_box, labelled, number, wide};
use egui::{vec2, RichText, Sense, TextEdit, Ui};

/// Between a group and the group it's in, in a tool's group: `Roughing/Big` is Big inside Roughing.
const GROUP_SEPARATOR: char = '/';

/// A group being dragged in the tool list.
#[derive(Clone)]
struct GroupDrag(String);

/// Draws the user's groups in the tool list, each holding its own groups and tools.
struct GroupTree<'a> {
    tools: &'a [Tool],
    groups: &'a [String],
    index: &'a mut usize,
    picked: &'a mut Option<String>,
    dropped: &'a mut Option<(usize, String)>,
    moved: &'a mut Option<(String, String)>,
    /// Only the tools with rates of their own for this material, when given.
    material: Option<&'a str>,
}

impl GroupTree<'_> {
    fn show(&mut self, ui: &mut Ui, group: &str) {
        let name = group.rsplit(GROUP_SEPARATOR).next().unwrap_or(group);
        let id = ui.make_persistent_id(("tool-group", group));
        let state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true);
        let (_, header, _) = state
            .show_header(ui, |ui| {
                let r = ui.selectable_label(self.picked.as_deref() == Some(group), name).interact(Sense::click_and_drag());
                r.dnd_set_drag_payload(GroupDrag(group.to_string()));
                if r.clicked() {
                    *self.picked = Some(group.to_string());
                }
                if let Some(i) = r.dnd_release_payload::<usize>() {
                    *self.dropped = Some((*i, group.to_string()));
                }
                if let Some(g) = r.dnd_release_payload::<GroupDrag>() {
                    *self.moved = Some((g.0.clone(), group.to_string()));
                }
            })
            .body(|ui| {
                let prefix = format!("{group}{GROUP_SEPARATOR}");
                for inner in self.groups.iter().filter(|g| g.strip_prefix(&prefix).is_some_and(|rest| !rest.contains(GROUP_SEPARATOR))) {
                    self.show(ui, inner);
                }
                for i in (0..self.tools.len()).filter(|i| self.tools[*i].group == group && listed(&self.tools[*i], self.material)) {
                    let r = ui
                        .selectable_label(*self.index == i && self.picked.is_none(), self.tools[i].name.as_str())
                        .interact(Sense::click_and_drag());
                    // Where the tool sits among the groups.
                    let r = r.on_hover_text(group.replace(GROUP_SEPARATOR, " > "));
                    r.dnd_set_drag_payload(i);
                    if r.clicked() {
                        *self.index = i;
                        *self.picked = None;
                    }
                }
            });
        let _ = header;
    }
}

impl App {
    pub(crate) fn open_tool_list(&mut self, target: Option<u8>) {
        self.tool_list.edit = Some(self.doc.tools.clone());
        self.tool_list.groups_edit = self.doc.tool_groups.clone();
        self.tool_list.group_picked = None;
        self.tool_list.target = target;
        self.tool_list.open = true;
    }

    pub(crate) fn tool_list(&mut self, ctx: &egui::Context) {
        let Some(mut tools) = self.tool_list.edit.clone() else { return };
        // The material being cut, the job's: chosen in the tool's form, kept with the job.
        let mut chosen = self
            .doc
            .cut_material
            .as_deref()
            .and_then(crate::cam::rates::Material::from_key)
            .and_then(|m| crate::cam::rates::MATERIALS.iter().position(|x| *x == m))
            .unwrap_or(0);
        let chosen_before = chosen;
        // The CNC machine in use, whose own rates a tool may keep.
        let machine: Option<String> = self.machine_in_use().map(|m| m.name.clone());
        // Only the tools set for the job's material, when asked.
        let keep_to: Option<String> = self.tool_list.for_material.then(|| crate::cam::rates::MATERIALS[chosen].key().to_string());
        let mut close: Option<bool> = None;
        let mut open = true;
        self.tool_list.index = self.tool_list.index.min(tools.len().saturating_sub(1));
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
                            let Some(t) = tools.get_mut(self.tool_list.index) else { return };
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
            self.doc.cut_material = Some(crate::cam::rates::MATERIALS[chosen].key().to_string());
            self.dirty = true;
        }
        self.tool_list_finish(tools, close);
    }

    /// The tree of the tools on the left, with its buttons.
    fn tool_tree_column(&mut self, ui: &mut Ui, tools: &mut Vec<Tool>, chosen: usize, keep_to: Option<&str>) {
        ui.set_width(226.0);
        let material_name = crate::cam::rates::MATERIALS[chosen].name();
        ui.checkbox(&mut self.tool_list.for_material, tf!("Only those set for {}", material_name)).on_hover_text(crate::i18n::tr(
            "Lists only the tools with rates of their own for the material being cut (Keep for ... in a tool's form).",
        ));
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
                        self.tool_list.index = tools.len() - 1;
                        self.tool_list.group_picked = None;
                    }
                } else if let Some(t) = tools.get_mut(i) {
                    t.group = group;
                    self.tool_list.index = i;
                    self.tool_list.group_picked = None;
                }
            }
            if let Some((group, into)) = moved {
                if let Some(now) = move_group(&mut self.tool_list.groups_edit, tools, &group, &into) {
                    self.tool_list.group_picked = Some(now);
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
            let groups = group_paths(&self.tool_list.groups_edit, tools);
            let mut tree = GroupTree {
                tools,
                groups: &groups,
                index: &mut self.tool_list.index,
                picked: &mut self.tool_list.group_picked,
                dropped,
                moved,
                material: keep_to,
            };
            for top in groups.iter().filter(|g| !g.contains(GROUP_SEPARATOR)) {
                tree.show(ui, top);
            }
            for (metric, group) in [(false, crate::i18n::tr("Imperial Tools")), (true, crate::i18n::tr("Metric Tools"))] {
                let shown = egui::CollapsingHeader::new(group).default_open(true).show(ui, |ui| {
                    for (kind, name) in [
                        (ToolKind::EndMill, crate::i18n::tr("End Mills")),
                        (ToolKind::BallNose, crate::i18n::tr("Ball Nose")),
                        (ToolKind::VBit, crate::i18n::tr("V-Bits")),
                        (ToolKind::Engraving, crate::i18n::tr("Engraving")),
                        (ToolKind::Drill, crate::i18n::tr("Drills")),
                    ] {
                        let ids: Vec<usize> = (0..tools.len())
                            .filter(|i| {
                                tools[*i].metric == metric
                                    && tools[*i].kind == kind
                                    && tools[*i].group.is_empty()
                                    && listed(&tools[*i], keep_to)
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
                                            self.tool_list.index == i && self.tool_list.group_picked.is_none(),
                                            tools[i].name.as_str(),
                                        )
                                        .interact(Sense::click_and_drag());
                                    r.dnd_set_drag_payload(i);
                                    if r.clicked() {
                                        self.tool_list.index = i;
                                        self.tool_list.group_picked = None;
                                    }
                                }
                            });
                    }
                });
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

    /// New, Copy and Delete.
    fn tool_buttons(&mut self, ui: &mut Ui, tools: &mut Vec<Tool>) {
        ui.horizontal(|ui| {
            if wide(ui, crate::i18n::tr("New ..."), 68.0).clicked() {
                let mut t = toolpath::default_tools().remove(1);
                t.name = crate::i18n::tr("New Tool").into();
                t.number = tools.iter().map(|t| t.number).max().unwrap_or(0) + 1;
                // With a group chosen, the new tool goes straight into it.
                t.group = self.tool_list.group_picked.clone().unwrap_or_default();
                tools.push(t);
                self.tool_list.index = tools.len() - 1;
            }
            if wide(ui, crate::i18n::tr("Copy ..."), 68.0).clicked() {
                if let Some(mut t) = tools.get(self.tool_list.index).cloned() {
                    t.name += crate::i18n::tr(" copy");
                    t.number = tools.iter().map(|t| t.number).max().unwrap_or(0) + 1;
                    tools.push(t);
                    self.tool_list.index = tools.len() - 1;
                }
            }
            if ui.add_enabled(tools.len() > 1, egui::Button::new(crate::i18n::tr("Delete")).min_size(vec2(68.0, 20.0))).clicked() {
                tools.remove(self.tool_list.index);
                self.tool_list.index = self.tool_list.index.min(tools.len() - 1);
            }
        });
    }

    /// New Group: a name, then Apply makes the group, which tools are dragged onto.
    fn tool_new_group(&mut self, ui: &mut Ui) {
        match self.tool_list.new_group.take() {
            None => {
                if wide(ui, crate::i18n::tr("New Group"), 216.0).clicked() {
                    self.tool_list.new_group = Some(crate::i18n::tr("New Group").into());
                }
            }
            Some(mut name) => {
                let mut keep = true;
                ui.horizontal(|ui| {
                    ui.add(TextEdit::singleline(&mut name).desired_width(120.0));
                    if ui.add_enabled(!name.trim().is_empty(), egui::Button::new(crate::i18n::tr("Apply"))).clicked() {
                        // An empty group; tools are dragged onto it. With a group chosen, it goes inside that one.
                        let name = name.trim().replace(GROUP_SEPARATOR, "-");
                        let name = match &self.tool_list.group_picked {
                            Some(parent) => format!("{parent}{GROUP_SEPARATOR}{name}"),
                            None => name,
                        };
                        if !self.tool_list.groups_edit.contains(&name) {
                            self.tool_list.groups_edit.push(name);
                        }
                        keep = false;
                    }
                    if ui.button(crate::i18n::tr("Cancel")).clicked() {
                        keep = false;
                    }
                });
                if keep {
                    self.tool_list.new_group = Some(name);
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
                        None => self.message = Some(tf!("{} is not a tool list.", path.display())),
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
                            self.message = Some(tf!("Could not write {}: {e}", path.display()));
                        }
                    }
                }
            }
        });
    }

    /// The Cancel and OK buttons. Says how the window is to close, if it is.
    fn tool_footer(&mut self, ui: &mut Ui, tools: &[Tool]) -> Option<bool> {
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

    /// Takes the edited list into the job, or drops it.
    fn tool_list_finish(&mut self, tools: Vec<Tool>, close: Option<bool>) {
        match close {
            Some(true) => {
                if let (Some(target), Some(t)) = (self.tool_list.target, tools.get(self.tool_list.index)) {
                    self.tool_list.picked = Some((target, t.clone()));
                }
                self.doc.tools = tools;
                self.doc.tool_groups = std::mem::take(&mut self.tool_list.groups_edit);
                // Kept for this computer too: new jobs start with this list.
                self.remember_tools();
                self.tool_list.edit = None;
                self.tool_list.open = false;
            }
            Some(false) => {
                self.tool_list.edit = None;
                self.tool_list.open = false;
            }
            None => self.tool_list.edit = Some(tools),
        }
    }
}

/// The web addresses in a text: words starting with http:// or https://, without the punctuation
/// that ends a sentence.
pub(crate) fn web_links(text: &str) -> Vec<String> {
    text.split_whitespace()
        .filter(|w| w.starts_with("http://") || w.starts_with("https://"))
        .map(|w| w.trim_end_matches(['.', ',', ';', ':', ')', '!', '?']).to_string())
        .filter(|w| w.len() > 10)
        .collect()
}

/// Every group, with the groups holding them, sorted so each comes before what's inside it.
pub(crate) fn group_paths(empty: &[String], tools: &[Tool]) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for g in empty.iter().chain(tools.iter().map(|t| &t.group)).filter(|g| !g.is_empty()) {
        let mut at = 0;
        while let Some(k) = g[at..].find(GROUP_SEPARATOR) {
            all.push(g[..at + k].to_string());
            at += k + 1;
        }
        all.push(g.clone());
    }
    all.sort();
    all.dedup();
    all
}

/// Puts `group`, with everything inside it, into `into` (the top when empty). Refused into itself
/// or into a group inside it. Gives the group's new name.
pub(crate) fn move_group(groups: &mut Vec<String>, tools: &mut [Tool], group: &str, into: &str) -> Option<String> {
    let inside = |g: &str, of: &str| g == of || g.strip_prefix(of).is_some_and(|rest| rest.starts_with(GROUP_SEPARATOR));
    if inside(into, group) {
        return None;
    }
    let leaf = group.rsplit(GROUP_SEPARATOR).next().unwrap_or(group);
    let now = if into.is_empty() { leaf.to_string() } else { format!("{into}{GROUP_SEPARATOR}{leaf}") };
    if now == group {
        return None;
    }
    let rename = |g: &mut String| {
        if inside(g, group) {
            *g = format!("{now}{}", &g[group.len()..]);
        }
    };
    // Groups that only held others keep existing through what's inside them; empty ones are listed.
    for g in groups.iter_mut() {
        rename(g);
    }
    if !groups.iter().any(|g| inside(g, &now)) {
        groups.push(now.clone());
    }
    for t in tools.iter_mut() {
        rename(&mut t.group);
    }
    groups.sort();
    groups.dedup();
    Some(now)
}

/// The form of the chosen tool, on the right.
fn tool_form(ui: &mut Ui, t: &mut Tool, chosen: &mut usize, machine: Option<&str>) {
    let unit = if t.metric { "mm" } else { crate::i18n::tr("inches") };
    tool_head(ui, t, unit);
    tool_kind_and_notes(ui, t);
    tool_size(ui, t);
    tool_cuts(ui, t, unit);
    tool_material(ui, t, chosen, machine);
    tool_number(ui, t);
}

/// The name of a tool, the bit drawn from the side, and the pattern its name can follow.
fn tool_head(ui: &mut Ui, t: &mut Tool, unit: &str) {
    // Burin's own layout: the bit drawn from the side with its sizes, its kind as
    // pictured choices, then plain headings with their icons.
    ui.horizontal(|ui| {
        bit_side_view(ui, t, unit);
        ui.vertical(|ui| {
            crate::ui::icon_caps(ui, Icon::Tools, crate::i18n::tr("The tool"));
            // Named from its pattern when it has one, kept up to date; else typed.
            if let Some(name) = t.name_from_pattern() {
                t.name = name;
            }
            let typed = t.name_format.trim().is_empty();
            ui.add_enabled(typed, TextEdit::singleline(&mut t.name).desired_width(f32::INFINITY).font(egui::FontId::proportional(14.0)));
        });
    });
    egui::CollapsingHeader::new(crate::i18n::tr("Name from a pattern"))
        .id_salt("tool-name-pattern")
        .default_open(!t.name_format.is_empty())
        .show(ui, |ui| {
            ui.add(TextEdit::singleline(&mut t.name_format).desired_width(theme::TOOL_TEXT_W).hint_text("{kind} {dia} {unit} {maker}"));
            ui.label(
                RichText::new(crate::i18n::tr("Fields: {kind} {dia} {unit} {angle} {number} {flute_length}, and the tool's own below."))
                    .size(11.0)
                    .color(theme::MUTED()),
            );
            ui.add(
                TextEdit::multiline(&mut t.name_values)
                    .desired_rows(2)
                    .desired_width(theme::TOOL_TEXT_W)
                    .hint_text(crate::i18n::tr("maker = ...\ncoating = ..."))
                    .font(egui::TextStyle::Monospace),
            );
        });
}

/// Its kind as pictured choices, its notes and the addresses in them.
fn tool_kind_and_notes(ui: &mut Ui, t: &mut Tool) {
    let kinds = [ToolKind::EndMill, ToolKind::BallNose, ToolKind::VBit, ToolKind::Engraving, ToolKind::Drill];
    let pics = [
        crate::ui::Pic::BitEndMill,
        crate::ui::Pic::BitBallNose,
        crate::ui::Pic::BitV,
        crate::ui::Pic::BitEngraving,
        crate::ui::Pic::BitDrill,
    ];
    let at = kinds.iter().position(|k| *k == t.kind).unwrap_or(0);
    let options: Vec<(Option<crate::ui::Pic>, &str)> = kinds.iter().zip(pics).map(|(k, p)| (Some(p), kind_name(*k))).collect();
    if let Some(k) = crate::ui::pictured_pills(ui, &options, at) {
        t.kind = kinds[k];
    }
    ui.add(TextEdit::multiline(&mut t.notes).desired_rows(2).desired_width(theme::TOOL_TEXT_W).hint_text(crate::i18n::tr("Notes")));
    // Web addresses in the notes (where the tool was bought, its data sheet) open in the browser.
    for link in web_links(&t.notes) {
        ui.hyperlink_to(RichText::new(&link).size(11.5), &link);
    }
}

/// Its diameter, unit and angle.
fn tool_size(ui: &mut Ui, t: &mut Tool) {
    ui.add_space(theme::GAP_GROUP);
    crate::ui::icon_caps(ui, Icon::Measure, crate::i18n::tr("Its size"));
    ui.horizontal(|ui| {
        labelled(ui, crate::i18n::tr("Diameter"), theme::LABEL_TOOL_FORM, &mut t.dia, theme::FIELD_TOOL_FORM, "");
        let before = t.metric;
        egui::ComboBox::from_id_salt("tool_unit")
            .selected_text(if t.metric { "mm" } else { crate::i18n::tr("inches") })
            .width(70.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut t.metric, false, crate::i18n::tr("inches"));
                ui.selectable_value(&mut t.metric, true, "mm");
            });
        if before != t.metric {
            let wanted = t.metric;
            t.metric = before;
            *t = t.in_units(wanted);
        }
    });
    if matches!(t.kind, ToolKind::VBit | ToolKind::Engraving) {
        labelled(
            ui,
            crate::i18n::tr("Included Angle"),
            theme::LABEL_TOOL_FORM,
            &mut t.angle,
            theme::FIELD_TOOL_FORM,
            crate::i18n::tr("degrees"),
        );
    }
}

/// How it cuts and how fast: depths, stepover, spindle speed and feed rates.
fn tool_cuts(ui: &mut Ui, t: &mut Tool, unit: &str) {
    ui.add_space(theme::GAP_GROUP);
    crate::ui::icon_caps(ui, Icon::TpProfile, crate::i18n::tr("How it cuts"));
    labelled(ui, crate::i18n::tr("Pass Depth"), theme::LABEL_TOOL_FORM, &mut t.pass_depth, theme::FIELD_TOOL_FORM, unit);
    labelled(ui, crate::i18n::tr("Flute Length"), theme::LABEL_TOOL_FORM, &mut t.flute_length, theme::FIELD_TOOL_FORM, unit);
    ui.label(RichText::new(crate::i18n::tr("How deep it can cut. 0 if not known.")).size(11.5).color(theme::MUTED()));
    ui.horizontal(|ui| {
        let mut across = t.dia * t.stepover;
        if labelled(ui, crate::i18n::tr("Stepover"), theme::LABEL_TOOL_FORM, &mut across, theme::FIELD_TOOL_FORM, unit) && t.dia > 0.0 {
            t.stepover = (across / t.dia).clamp(0.005, 1.0);
        }
        let mut percent = t.stepover * 100.0;
        if number(ui, &mut percent, 50.0) {
            t.stepover = (percent / 100.0).clamp(0.005, 1.0);
        }
        ui.label("%");
    });
    ui.add_space(theme::GAP_GROUP);
    crate::ui::icon_caps(ui, Icon::Clock, crate::i18n::tr("How fast"));
    labelled(ui, crate::i18n::tr("Spindle Speed"), theme::LABEL_TOOL_FORM, &mut t.rpm, theme::FIELD_TOOL_FORM, crate::i18n::tr("rpm"));
    rate_fields(ui, t, unit, theme::LABEL_TOOL_FORM, theme::FIELD_TOOL_FORM);
}

/// The material being cut: starting points, and the tool's own rates for it, kept and brought back.
fn tool_material(ui: &mut Ui, t: &mut Tool, chosen: &mut usize, machine: Option<&str>) {
    // The material being cut (the job's): starting points from it and the tool's
    // size, and the tool's own rates for it, kept and brought back.
    let memory = egui::Id::unique("rates-material");
    let before = *chosen;
    let mut flutes: u32 = ui.data(|d| d.get_temp(memory.with("flutes"))).unwrap_or(2);
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt("rates-material").selected_text(crate::cam::rates::MATERIALS[*chosen].name()).width(130.0).show_ui(
            ui,
            |ui| {
                for (i, m) in crate::cam::rates::MATERIALS.iter().enumerate() {
                    let own = if t.for_materials.iter().any(|r| r.material == m.key()) {
                        format!("{} ✓", m.name())
                    } else {
                        m.name().to_string()
                    };
                    ui.selectable_value(chosen, i, own);
                }
            },
        );
        let mut many = flutes as usize;
        if count_box(ui, &mut many, 30.0) {
            flutes = many.clamp(1, 6) as u32;
        }
        ui.label(crate::i18n::tr(" flutes").trim());
        let tooltip = crate::i18n::tr(
            "Feed, plunge and pass depth from the usual chip load for this material and \
                size. Starting points: your tool maker's figures come first.",
        );
        if ui.button(crate::i18n::tr("Suggest")).on_hover_text(tooltip).clicked() {
            *t = crate::cam::rates::suggest(t, crate::cam::rates::MATERIALS[*chosen], flutes);
        }
    });
    let material = crate::cam::rates::MATERIALS[*chosen];
    // Kept for the machine in use alone, when asked.
    let mut on_machine: bool = ui.data(|d| d.get_temp(memory.with("on-machine"))).unwrap_or(false);
    if *chosen != before {
        crate::cam::rates::use_for(t, material, machine);
    }
    if let Some(name) = machine {
        ui.checkbox(&mut on_machine, tf!("Only on {}", name)).on_hover_text(crate::i18n::tr(
            "The rates kept are this machine's own: the other machines go on with those kept for any machine.",
        ));
    }
    let only_on = machine.filter(|_| on_machine);
    ui.horizontal_wrapped(|ui| {
        let tooltip = crate::i18n::tr(
            "These rates become this tool's own for this material: choosing the \
                material again, or this tool while cutting it, brings them back.",
        );
        if ui.button(tf!("Keep for {}", material.name())).on_hover_text(tooltip).clicked() {
            crate::cam::rates::keep_for(t, material, only_on);
        }
        let kept: Vec<String> = t
            .for_materials
            .iter()
            .filter_map(|r| {
                let name = crate::cam::rates::Material::from_key(&r.material)?.name();
                Some(if r.machine.is_empty() { name.to_string() } else { format!("{name} ({})", r.machine) })
            })
            .collect();
        if !kept.is_empty() {
            ui.label(RichText::new(tf!("Kept for: {}", kept.join(", "))).size(11.5).color(theme::MUTED()));
        }
    });
    ui.data_mut(|d| {
        d.insert_temp(memory.with("flutes"), flutes);
        d.insert_temp(memory.with("on-machine"), on_machine);
    });
}

/// The tool's number.
fn tool_number(ui: &mut Ui, t: &mut Tool) {
    ui.add_space(theme::GAP_GROUP);
    ui.horizontal(|ui| {
        bold(ui, crate::i18n::tr("Tool Number"));
        let mut n = t.number as usize;
        if count_box(ui, &mut n, 50.0) {
            t.number = n as u32;
        }
    });
}

/// The bit seen from the side, as big as the room allows, with its diameter across the cutting
/// end and the angle of a V or engraving bit.
fn bit_side_view(ui: &mut Ui, t: &Tool, unit: &str) {
    let (area, _) = ui.allocate_exact_size(vec2(96.0, 96.0), Sense::hover());
    let p = ui.painter_at(area);
    p.rect_filled(area, 8.0, theme::CARD());
    let pic = match t.kind {
        ToolKind::EndMill => crate::ui::Pic::BitEndMill,
        ToolKind::BallNose => crate::ui::Pic::BitBallNose,
        ToolKind::VBit => crate::ui::Pic::BitV,
        ToolKind::Engraving => crate::ui::Pic::BitEngraving,
        ToolKind::Drill => crate::ui::Pic::BitDrill,
    };
    let square = egui::Rect::from_min_size(area.min + vec2(18.0, 6.0), vec2(60.0, 60.0));
    crate::ui::draw_pic(&p, square, pic, theme::ACCENT);
    p.text(
        area.center_bottom() - vec2(0.0, 18.0),
        egui::Align2::CENTER_CENTER,
        format!("Ø {} {unit}", toolpath::trim(t.dia)),
        egui::FontId::proportional(11.0),
        theme::TEXT(),
    );
    if matches!(t.kind, ToolKind::VBit | ToolKind::Engraving) {
        p.text(
            area.center_bottom() - vec2(0.0, 6.0),
            egui::Align2::CENTER_CENTER,
            format!("{}°", toolpath::trim(t.angle)),
            egui::FontId::proportional(11.0),
            theme::MUTED(),
        );
    }
}

fn kind_name(k: ToolKind) -> &'static str {
    match k {
        ToolKind::EndMill => crate::i18n::tr("End Mill"),
        ToolKind::BallNose => crate::i18n::tr("Ball Nose"),
        ToolKind::VBit => crate::i18n::tr("V-Bit"),
        ToolKind::Engraving => crate::i18n::tr("Engraving"),
        ToolKind::Drill => crate::i18n::tr("Drill"),
    }
}

/// Whether a tool is listed: with a material to keep to, only one with its own rates for it.
fn listed(tool: &Tool, material: Option<&str>) -> bool {
    material.is_none_or(|m| tool.for_materials.iter().any(|r| r.material == m))
}
