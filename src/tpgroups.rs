//! Toolpath groups: toolpaths listed together under a name, folded away, shown or hidden together,
//! renamed, taken apart or deleted together. A group's toolpaths are kept next to each other in the
//! list, which is also the order they are cut in.

use crate::app::*;
use crate::i18n::tr;
use crate::icons::Icon;
use crate::theme;
use egui::{vec2, FontId, RichText, Sense, Stroke, Ui};

impl App {
    /// The groups of the toolpaths on the side being worked on, in list order.
    pub(crate) fn toolpath_groups(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for t in self.doc.toolpaths.iter().filter(|t| self.doc.toolpath_on_side(t)) {
            if let Some(g) = &t.group {
                if !out.contains(g) {
                    out.push(g.clone());
                }
            }
        }
        out
    }

    /// The first free group name, stopping at 99.
    fn next_group_name(&self) -> String {
        let named = |n: u32| tf!("Group {}", n);
        (1..100).map(named).find(|name| !self.doc.toolpaths.iter().any(|t| t.group.as_deref() == Some(name.as_str()))).unwrap_or_else(|| named(99))
    }

    /// Brings each group's toolpaths together, where its first one is, keeping their order.
    pub(crate) fn tidy_toolpath_groups(&mut self) {
        let selected = self.selected_tp.map(|i| self.doc.toolpaths[i].op.name.clone());
        let list = std::mem::take(&mut self.doc.toolpaths);
        let mut out: Vec<Toolpath> = Vec::with_capacity(list.len());
        let mut done: Vec<(String, u8, u8)> = Vec::new();
        for (i, t) in list.iter().enumerate() {
            match &t.group {
                None => out.push(t.clone()),
                Some(g) => {
                    // Groups belong to a sheet and side: the same name elsewhere is another group.
                    let key = (g.clone(), t.sheet, t.face);
                    if done.contains(&key) {
                        continue;
                    }
                    out.extend(list[i..].iter().filter(|u| u.group.as_ref() == Some(g) && u.sheet == t.sheet && u.face == t.face).cloned());
                    done.push(key);
                }
            }
        }
        self.doc.toolpaths = out;
        if let Some(name) = selected {
            self.selected_tp = self.doc.toolpaths.iter().position(|t| t.op.name == name).or(self.selected_tp);
        }
    }

    /// Puts the visible toolpaths of this side in a new group.
    pub(crate) fn group_visible_toolpaths(&mut self) {
        let chosen: Vec<usize> = (0..self.doc.toolpaths.len()).filter(|i| self.doc.toolpaths[*i].visible && self.doc.toolpath_on_side(&self.doc.toolpaths[*i])).collect();
        if chosen.is_empty() {
            self.status = tr("No visible toolpaths!").into();
            return;
        }
        self.checkpoint();
        let name = self.next_group_name();
        for i in &chosen {
            self.doc.toolpaths[*i].group = Some(name.clone());
        }
        self.tidy_toolpath_groups();
        self.status = tf!("{} toolpaths grouped in {}.", chosen.len(), name);
    }

    /// Puts toolpath `i` in group `name` (a new group when None), at the end of that group.
    pub(crate) fn put_in_group(&mut self, i: usize, name: Option<String>) {
        if i >= self.doc.toolpaths.len() {
            return;
        }
        self.checkpoint();
        let name = name.unwrap_or_else(|| self.next_group_name());
        let mut t = self.doc.toolpaths.remove(i);
        t.group = Some(name.clone());
        let (sheet, face) = (t.sheet, t.face);
        let after = self.doc.toolpaths.iter().rposition(|u| u.group.as_ref() == Some(&name) && u.sheet == sheet && u.face == face).map_or(i.min(self.doc.toolpaths.len()), |k| k + 1);
        self.doc.toolpaths.insert(after, t);
        self.selected_tp = Some(after);
    }

    /// Takes toolpath `i` out of its group, just after the group.
    pub(crate) fn take_out_of_group(&mut self, i: usize) {
        let Some(name) = self.doc.toolpaths.get(i).and_then(|t| t.group.clone()) else { return };
        self.checkpoint();
        let mut t = self.doc.toolpaths.remove(i);
        t.group = None;
        let (sheet, face) = (t.sheet, t.face);
        let after = self.doc.toolpaths.iter().rposition(|u| u.group.as_ref() == Some(&name) && u.sheet == sheet && u.face == face).map_or(i.min(self.doc.toolpaths.len()), |k| k + 1);
        self.doc.toolpaths.insert(after, t);
        self.selected_tp = Some(after);
    }

    fn group_members(&self, name: &str) -> Vec<usize> {
        (0..self.doc.toolpaths.len()).filter(|i| self.doc.toolpath_on_side(&self.doc.toolpaths[*i]) && self.doc.toolpaths[*i].group.as_deref() == Some(name)).collect()
    }

    pub(crate) fn ungroup_toolpaths(&mut self, name: &str) {
        self.checkpoint();
        for i in self.group_members(name) {
            self.doc.toolpaths[i].group = None;
        }
    }

    pub(crate) fn rename_toolpath_group(&mut self, old: &str, new: &str) {
        let new = new.trim();
        if new.is_empty() || new == old {
            return;
        }
        self.checkpoint();
        // Joining a group already called that, it goes in with it.
        for i in self.group_members(old) {
            self.doc.toolpaths[i].group = Some(new.to_string());
        }
        if let Some(f) = self.tp_folded.iter_mut().find(|f| *f == old) {
            *f = new.to_string();
        }
        self.tidy_toolpath_groups();
    }

    pub(crate) fn delete_toolpath_group(&mut self, name: &str) {
        let members = self.group_members(name);
        if members.is_empty() {
            return;
        }
        self.checkpoint();
        for i in members.iter().rev() {
            self.doc.toolpaths.remove(*i);
        }
        self.selected_tp = (!self.doc.toolpaths.is_empty()).then(|| members[0].min(self.doc.toolpaths.len() - 1));
        self.reset_preview();
        self.status = tf!("{} deleted with its {} toolpaths.", name, members.len());
    }

    /// A group's line in the toolpath list: fold arrow, show/hide all, its name (renamed in place)
    /// and how many it holds, with its menu on a right click. Says whether its toolpaths show.
    pub(crate) fn group_header(&mut self, ui: &mut Ui, name: &str) -> bool {
        let members = self.group_members(name);
        let folded = self.tp_folded.iter().any(|f| f == name);
        let mut open = !folded;
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            let mut all = members.iter().all(|i| self.doc.toolpaths[*i].visible);
            if ui.checkbox(&mut all, "").on_hover_text(tr("Show or hide the group's toolpaths")).changed() {
                for i in &members {
                    self.doc.toolpaths[*i].visible = all;
                }
            }
            let (r, arrow) = ui.allocate_exact_size(vec2(14.0, 20.0), Sense::click());
            let c = r.center();
            let pts = if open { vec![c + vec2(-4.0, -2.0), c + vec2(4.0, -2.0), c + vec2(0.0, 3.0)] } else { vec![c + vec2(-2.0, -4.0), c + vec2(3.0, 0.0), c + vec2(-2.0, 4.0)] };
            ui.painter().add(egui::Shape::convex_polygon(pts, theme::MUTED(), Stroke::NONE));
            crate::ui::label_widget(&arrow, tr("Fold the group"));
            let (r, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
            crate::icons::paint(ui.painter(), r, Icon::TpGroup, true);
            let renaming = self.tp_group_rename.as_ref().is_some_and(|(old, _)| old == name);
            let mut toggle = arrow.clicked();
            if renaming {
                let mut text = self.tp_group_rename.as_ref().map(|(_, t)| t.clone()).unwrap_or_default();
                let edit = ui.add(egui::TextEdit::singleline(&mut text).desired_width(150.0));
                edit.request_focus();
                if let Some((_, t)) = &mut self.tp_group_rename {
                    *t = text.clone();
                }
                if edit.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    self.tp_group_rename = None;
                    self.rename_toolpath_group(name, &text);
                }
            } else {
                let galley = ui.painter().layout_no_wrap(name.to_string(), FontId::proportional(13.5), theme::TEXT());
                let (rect, resp) = ui.allocate_exact_size(galley.size() + vec2(6.0, 2.0), Sense::click());
                ui.painter().galley(rect.min + vec2(3.0, 1.0), galley, theme::TEXT());
                ui.label(RichText::new(format!("({})", members.len())).size(12.0).color(theme::MUTED()));
                crate::ui::label_widget(&resp, name);
                if resp.double_clicked() {
                    self.tp_group_rename = Some((name.to_string(), name.to_string()));
                } else if resp.clicked() {
                    toggle = true;
                }
                resp.context_menu(|ui| {
                    ui.set_min_width(220.0);
                    if crate::ui::worded_button(ui, true, Icon::Edit, tr("Rename group")).clicked() {
                        self.tp_group_rename = Some((name.to_string(), name.to_string()));
                        ui.close();
                    }
                    if crate::ui::worded_button(ui, true, Icon::Ungroup, tr("Ungroup")).clicked() {
                        self.ungroup_toolpaths(name);
                        ui.close();
                    }
                    if crate::ui::worded_button(ui, true, Icon::Trash, tr("Delete the group and its toolpaths")).clicked() {
                        self.delete_toolpath_group(name);
                        ui.close();
                    }
                });
            }
            if toggle {
                if folded {
                    self.tp_folded.retain(|f| f != name);
                } else {
                    self.tp_folded.push(name.to_string());
                }
                open = folded;
            }
        });
        open
    }

    /// The right-click menu of a toolpath in the list: groups to put it in, or take it out.
    pub(crate) fn toolpath_group_menu(&mut self, ui: &mut Ui, i: usize) {
        ui.set_min_width(220.0);
        let current = self.doc.toolpaths.get(i).and_then(|t| t.group.clone());
        if crate::ui::worded_button(ui, true, Icon::TpGroup, tr("Put in a new group")).clicked() {
            self.put_in_group(i, None);
            ui.close();
        }
        for g in self.toolpath_groups().into_iter().filter(|g| Some(g) != current.as_ref()) {
            if crate::ui::worded_button(ui, true, Icon::TpGroup, &tf!("Move to {}", g)).clicked() {
                self.put_in_group(i, Some(g));
                ui.close();
            }
        }
        if current.is_some() && crate::ui::worded_button(ui, true, Icon::Ungroup, tr("Take out of the group")).clicked() {
            self.take_out_of_group(i);
            ui.close();
        }
    }
}
