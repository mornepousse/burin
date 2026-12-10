//! Toolpath groups: toolpaths listed together under a name, folded away, shown or hidden together,
//! renamed, taken apart or deleted together. A group's toolpaths are kept next to each other in the
//! list, which is also the order they are cut in.

use crate::i18n::tr;
use crate::ui::app::*;
use crate::ui::icons::Icon;
use crate::ui::theme;
use egui::{vec2, FontId, RichText, Sense, Stroke, Ui};

/// Where a toolpath dragged in the list was dropped.
#[derive(Clone, Debug, PartialEq)]
pub enum TpDrop {
    /// Before or after another toolpath: it goes there, in that toolpath's group (or none).
    Row { target: usize, after: bool },
    /// On a group's line: it goes at the end of that group.
    Group(String),
    /// Under the list: it goes last, in no group.
    End,
}

impl App {
    /// Moves toolpath `src` where it was dropped. The list stays the cutting order, a group's
    /// toolpaths together.
    pub(crate) fn drop_toolpath(&mut self, src: usize, drop: TpDrop) {
        if src >= self.doc.toolpaths.len() {
            return;
        }
        match drop {
            TpDrop::Group(name) => {
                if self.doc.toolpaths[src].group.as_deref() != Some(name.as_str()) {
                    self.put_in_group(src, Some(name));
                }
            }
            TpDrop::Row { target, after } => {
                if target == src || target >= self.doc.toolpaths.len() {
                    return;
                }
                let group = self.doc.toolpaths[target].group.clone();
                // Among a group's toolpaths only one with the group's tool can go.
                if let Some(g) = &group {
                    if !self.fits_group(src, g) {
                        self.refuse_group(src, g);
                        return;
                    }
                }
                self.checkpoint();
                let mut t = self.doc.toolpaths.remove(src);
                let target = if src < target { target - 1 } else { target };
                let at = (target + usize::from(after)).min(self.doc.toolpaths.len());
                t.group = group;
                let name = t.op.name.clone();
                self.doc.toolpaths.insert(at, t);
                self.selected_tp = Some(at);
                self.tidy_toolpath_groups();
                self.status = tf!("{} moved.", name);
            }
            TpDrop::End => {
                self.checkpoint();
                let mut t = self.doc.toolpaths.remove(src);
                t.group = None;
                self.doc.toolpaths.push(t);
                self.selected_tp = Some(self.doc.toolpaths.len() - 1);
                self.tidy_toolpath_groups();
            }
        }
        self.reset_preview();
    }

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
        (1..100)
            .map(named)
            .find(|name| !self.doc.toolpaths.iter().any(|t| t.group.as_deref() == Some(name.as_str())))
            .unwrap_or_else(|| named(99))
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

    /// The tool of a group: its first toolpath's (but `leaving`'s, which is on its way out).
    pub(crate) fn group_tool(&self, name: &str, leaving: Option<usize>) -> Option<crate::cam::toolpath::Tool> {
        self.group_members(name).into_iter().find(|i| Some(*i) != leaving).map(|i| self.doc.toolpaths[i].op.tool.clone())
    }

    /// Whether toolpath `i` can go in group `name`: a group's toolpaths all use the same tool.
    pub(crate) fn fits_group(&self, i: usize, name: &str) -> bool {
        let Some(t) = self.doc.toolpaths.get(i) else { return false };
        self.group_tool(name, Some(i)).is_none_or(|tool| same_tool(&tool, &t.op.tool))
    }

    fn refuse_group(&mut self, i: usize, name: &str) {
        let tool = self.group_tool(name, Some(i)).map(|t| t.name).unwrap_or_default();
        let own = self.doc.toolpaths.get(i).map(|t| t.op.tool.name.clone()).unwrap_or_default();
        self.status = tf!(
            "{} uses {}, and the toolpaths of {} use {}: a group holds toolpaths with the same tool only.",
            self.doc.toolpaths.get(i).map(|t| t.op.name.clone()).unwrap_or_default(),
            own,
            name,
            tool
        );
    }

    /// Whether the visible toolpaths of this side all use the same tool, so they can be grouped.
    pub(crate) fn visible_share_a_tool(&self) -> bool {
        let mut tools = self.doc.toolpaths.iter().filter(|t| t.visible && self.doc.toolpath_on_side(t)).map(|t| &t.op.tool);
        let Some(first) = tools.next() else { return false };
        tools.all(|t| same_tool(first, t))
    }

    /// Puts the visible toolpaths of this side in a new group.
    pub(crate) fn group_visible_toolpaths(&mut self) {
        let chosen: Vec<usize> = (0..self.doc.toolpaths.len())
            .filter(|i| self.doc.toolpaths[*i].visible && self.doc.toolpath_on_side(&self.doc.toolpaths[*i]))
            .collect();
        if chosen.is_empty() {
            self.status = tr("No visible toolpaths!").into();
            return;
        }
        if !self.visible_share_a_tool() {
            let mut tools: Vec<String> = Vec::new();
            for i in &chosen {
                let name = self.doc.toolpaths[*i].op.tool.name.clone();
                if !tools.contains(&name) {
                    tools.push(name);
                }
            }
            self.message = Some(tf!("A group holds toolpaths with the same tool only, and the visible ones use several:\n\n{}\n\nShow only those of one tool, then group them.", tools.join("\n")));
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
        if let Some(g) = &name {
            if !self.fits_group(i, g) {
                self.refuse_group(i, g);
                return;
            }
        }
        self.checkpoint();
        let name = name.unwrap_or_else(|| self.next_group_name());
        let mut t = self.doc.toolpaths.remove(i);
        t.group = Some(name.clone());
        let (sheet, face) = (t.sheet, t.face);
        let after = self
            .doc
            .toolpaths
            .iter()
            .rposition(|u| u.group.as_ref() == Some(&name) && u.sheet == sheet && u.face == face)
            .map_or(i.min(self.doc.toolpaths.len()), |k| k + 1);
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
        let after = self
            .doc
            .toolpaths
            .iter()
            .rposition(|u| u.group.as_ref() == Some(&name) && u.sheet == sheet && u.face == face)
            .map_or(i.min(self.doc.toolpaths.len()), |k| k + 1);
        self.doc.toolpaths.insert(after, t);
        self.selected_tp = Some(after);
    }

    fn group_members(&self, name: &str) -> Vec<usize> {
        (0..self.doc.toolpaths.len())
            .filter(|i| self.doc.toolpath_on_side(&self.doc.toolpaths[*i]) && self.doc.toolpaths[*i].group.as_deref() == Some(name))
            .collect()
    }

    pub(crate) fn ungroup_toolpaths(&mut self, name: &str) {
        self.checkpoint();
        self.doc.optimized_groups.retain(|g| g != name);
        for i in self.group_members(name) {
            self.doc.toolpaths[i].group = None;
        }
    }

    pub(crate) fn rename_toolpath_group(&mut self, old: &str, new: &str) {
        let new = new.trim();
        if new.is_empty() || new == old {
            return;
        }
        // Renamed as another group, it joins it: only with the same tool.
        if let (Some(a), Some(b)) = (self.group_tool(old, None), self.group_tool(new, None)) {
            if !same_tool(&a, &b) {
                self.status = tf!("{} already holds toolpaths with another tool: a group holds toolpaths with the same tool only.", new);
                return;
            }
        }
        self.checkpoint();
        // Joining a group already called that, it goes in with it.
        for i in self.group_members(old) {
            self.doc.toolpaths[i].group = Some(new.to_string());
        }
        if let Some(f) = self.tp_list.folded.iter_mut().find(|f| *f == old) {
            *f = new.to_string();
        }
        if self.group_optimized(old) {
            self.doc.optimized_groups.retain(|g| g != old);
            if !self.group_optimized(new) {
                self.doc.optimized_groups.push(new.to_string());
            }
        }
        self.tidy_toolpath_groups();
    }

    pub(crate) fn delete_toolpath_group(&mut self, name: &str) {
        let members = self.group_members(name);
        if members.is_empty() {
            return;
        }
        self.checkpoint();
        self.doc.optimized_groups.retain(|g| g != name);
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
        let folded = self.tp_list.folded.iter().any(|f| f == name);
        let mut open = !folded;
        let row = ui.horizontal(|ui| {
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
            crate::ui::icons::paint(ui.painter(), r, Icon::TpGroup, true);
            let renaming = self.tp_list.group_rename.as_ref().is_some_and(|(old, _)| old == name);
            let mut toggle = arrow.clicked();
            if renaming {
                let mut text = self.tp_list.group_rename.as_ref().map(|(_, t)| t.clone()).unwrap_or_default();
                let edit = ui.add(egui::TextEdit::singleline(&mut text).desired_width(150.0));
                edit.request_focus();
                if let Some((_, t)) = &mut self.tp_list.group_rename {
                    *t = text.clone();
                }
                if edit.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    self.tp_list.group_rename = None;
                    self.rename_toolpath_group(name, &text);
                }
            } else {
                let galley = ui.painter().layout_no_wrap(name.to_string(), FontId::proportional(13.5), theme::TEXT());
                let (rect, resp) = ui.allocate_exact_size(galley.size() + vec2(6.0, 2.0), Sense::click());
                ui.painter().galley(rect.min + vec2(3.0, 1.0), galley, theme::TEXT());
                ui.label(RichText::new(format!("({})", members.len())).size(12.0).color(theme::MUTED()));
                crate::ui::label_widget(&resp, name);
                if resp.double_clicked() {
                    self.tp_list.group_rename = Some((name.to_string(), name.to_string()));
                } else if resp.clicked() {
                    toggle = true;
                }
                let tools = self.group_members(name);
                let mixed = tools.windows(2).any(|w| !same_tool(&self.doc.toolpaths[w[0]].op.tool, &self.doc.toolpaths[w[1]].op.tool));
                if mixed {
                    ui.label(RichText::new(tr("several tools")).size(11.5).color(theme::WARNING)).on_hover_text(tr("A group should hold toolpaths with the same tool only: take out those with another tool."));
                }
                if self.group_optimized(name) {
                    ui.label(RichText::new(tr("optimised")).size(11.5).color(theme::ACCENT)).on_hover_text(tr("In the machine file this group is cut tool by tool, and with each tool part by part: a part's cuts in the list's order, then the nearest part."));
                }
                resp.context_menu(|ui| {
                    ui.set_min_width(260.0);
                    let mut on = self.group_optimized(name);
                    if ui.checkbox(&mut on, tr("Optimise the order")).on_hover_text(tr("In the machine file this group is cut tool by tool, and with each tool part by part: a part's cuts in the list's order, then the nearest part.")).changed() {
                        self.set_group_optimized(name, on);
                    }
                    ui.separator();
                    if crate::ui::worded_button(ui, true, Icon::Edit, tr("Rename group")).clicked() {
                        self.tp_list.group_rename = Some((name.to_string(), name.to_string()));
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
                    self.tp_list.folded.retain(|f| f != name);
                } else {
                    self.tp_list.folded.push(name.to_string());
                }
                open = folded;
            }
        }).response;
        // A toolpath dropped on the group's line goes in the group.
        if row.dnd_hover_payload::<usize>().is_some() {
            ui.painter().rect_stroke(row.rect.expand(1.0), 4.0, Stroke::new(1.5, theme::ACCENT), egui::StrokeKind::Inside);
        }
        if let Some(src) = row.dnd_release_payload::<usize>() {
            self.tp_list.drop = Some((*src, TpDrop::Group(name.to_string())));
        }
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
            // Only the groups with this toolpath's tool can take it.
            let fits = self.fits_group(i, &g);
            let resp = crate::ui::worded_button(ui, fits, Icon::TpGroup, &tf!("Move to {}", g));
            if !fits {
                resp.on_hover_text(tr("Its toolpaths use another tool."));
            } else if resp.clicked() {
                self.put_in_group(i, Some(g));
                ui.close();
            }
        }
        if current.is_some() && crate::ui::worded_button(ui, true, Icon::Ungroup, tr("Take out of the group")).clicked() {
            self.take_out_of_group(i);
            ui.close();
        }
        // To the other face of a two-sided job.
        if self.doc.job.two_sided {
            ui.separator();
            if crate::ui::worded_button(ui, true, Icon::SideBottom, tr("Move to the other face")).clicked() {
                self.move_toolpath_to_other_face(i);
                ui.close();
            }
        }
        // To another sheet, with its moves.
        let here = self.doc.toolpaths.get(i).map_or(0, |t| t.sheet as usize);
        if self.doc.sheet_count() > 1 {
            ui.separator();
            for k in (0..self.doc.sheet_count()).filter(|k| *k != here) {
                if crate::ui::worded_button(ui, true, Icon::TileSide, &tf!("Move to sheet {}", self.doc.sheet_name(k))).clicked() {
                    self.move_toolpath_to_sheet(i, k);
                    ui.close();
                }
            }
        }
    }
}

/// Toolpaths whose cuts can go together in one run of the machine, whatever kind of cut they are:
/// the same cutter and the same rates.
fn same_run(a: &Toolpath, b: &Toolpath) -> bool {
    let (s, t) = (&a.op.tool, &b.op.tool);
    s.same_cutter(t)
        && (s.feed - t.feed).abs() < crate::geom::SAME
        && (s.plunge - t.plunge).abs() < crate::geom::SAME
        && (s.rpm - t.rpm).abs() < crate::geom::SAME
}

impl App {
    pub(crate) fn group_optimized(&self, name: &str) -> bool {
        self.doc.optimized_groups.iter().any(|g| g == name)
    }

    pub(crate) fn set_group_optimized(&mut self, name: &str, on: bool) {
        if self.group_optimized(name) == on {
            return;
        }
        self.checkpoint();
        if on {
            self.doc.optimized_groups.push(name.to_string());
        } else {
            self.doc.optimized_groups.retain(|g| g != name);
        }
        self.dirty = true;
    }

    /// The toolpaths going in the machine file with the optimised groups put in order: in each
    /// such group, the toolpaths of one kind (same cutter and rates) are cut together, the nearest
    /// part next, each part's cuts kept together in their order; each kind in the order it first
    /// comes in the group, starting where the one before ended. None when no group asks for it.
    pub(crate) fn optimized_for_output(&self, chosen: &[&Toolpath]) -> Option<Vec<Toolpath>> {
        self.optimized_with_origin(chosen).map(|list| list.into_iter().map(|(_, t)| t).collect())
    }

    /// The same, each with where its first toolpath is in `chosen`.
    pub(crate) fn optimized_with_origin(&self, chosen: &[&Toolpath]) -> Option<Vec<(usize, Toolpath)>> {
        if !chosen.iter().any(|t| t.group.as_deref().is_some_and(|g| self.group_optimized(g))) {
            return None;
        }
        // Worked out once for the same toolpaths: windows ask again at every frame.
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for t in chosen {
            (std::sync::Arc::as_ptr(&t.moves) as usize, t.moves.len(), &t.group, &t.op.name).hash(&mut h);
        }
        self.doc.optimized_groups.hash(&mut h);
        let m = self.doc.machine_on_job();
        for v in [m.home[0], m.home[1], m.home[2], m.safe_z] {
            v.to_bits().hash(&mut h);
        }
        let key = h.finish();
        if let Some((k, list)) = self.tp_list.optimized.borrow().as_ref() {
            if *k == key {
                return Some(list.clone());
            }
        }
        let list = self.optimized_uncached(chosen);
        *self.tp_list.optimized.borrow_mut() = Some((key, list.clone()));
        Some(list)
    }

    fn optimized_uncached(&self, chosen: &[&Toolpath]) -> Vec<(usize, Toolpath)> {
        let machine = self.doc.machine_on_job();
        let mut out: Vec<(usize, Toolpath)> = Vec::new();
        let mut at = machine.home;
        let mut i = 0;
        while i < chosen.len() {
            let t = chosen[i];
            let Some(g) = t.group.clone().filter(|g| self.group_optimized(g)) else {
                if let Some(m) = t.moves.iter().rev().find(|m| !m.rapid) {
                    at = m.p;
                }
                out.push((i, t.clone()));
                i += 1;
                continue;
            };
            // The run of this group's toolpaths, then its tools in the order they first come.
            let mut end = i;
            while end < chosen.len() && chosen[end].group.as_deref() == Some(g.as_str()) {
                end += 1;
            }
            let run = &chosen[i..end];
            let mut kinds: Vec<Vec<&Toolpath>> = Vec::new();
            for t in run {
                match kinds.iter_mut().find(|k| same_run(k[0], t)) {
                    Some(k) => k.push(t),
                    None => kinds.push(vec![t]),
                }
            }
            for kind in kinds {
                let first = kind[0];
                let lists: Vec<&[crate::cam::toolpath::Move]> = kind.iter().map(|t| t.moves.as_slice()).collect();
                if lists.iter().all(|m| crate::cam::toolpath::cuts_of(m, 0).is_empty()) {
                    continue;
                }
                // Part by part: each part's cuts in the list's order (passes depth by depth), the
                // parts in the shortest way found, from where the tool before ended.
                let metric = first.op.tool.metric;
                let same_spot = if metric { crate::cam::toolpath::SAME_SPOT_MM } else { crate::cam::toolpath::SAME_SPOT_MM / 25.4 };
                let ordered = parts_in_order(&lists, at);
                let moves = std::sync::Arc::new(crate::cam::toolpath::join_cuts(ordered.iter(), machine, same_spot));
                if let Some(m) = moves.iter().rev().find(|m| !m.rapid) {
                    at = m.p;
                }
                let mut joined = first.clone();
                if kind.len() > 1 {
                    // Named by its kind of cut when they share one, else by its tool.
                    let one_kind = kind.iter().all(|t| t.op.kind == first.op.kind);
                    joined.op.name =
                        format!("{} - {}", g, if one_kind { first.op.kind.title().to_string() } else { first.op.tool.name.clone() });
                }
                joined.moves = moves.clone();
                joined.kept_moves = Some(moves);
                joined.kept_steps = None;
                let origin = chosen.iter().position(|c| std::ptr::eq(*c, first)).unwrap_or(i);
                out.push((origin, joined));
            }
            i = end;
        }
        out
    }
}

/// The cuts of one tool's toolpaths, part by part. A part is the cuts that overlap seen from above
/// (a pocket's passes, the holes and pockets inside an outline and the outline itself); its cuts go
/// in the order of the list, so a pocket listed before its outline is cut first, each pass before
/// the deeper one. The parts go in the shortest way found, starting from `from`.
pub(crate) fn parts_in_order(lists: &[&[crate::cam::toolpath::Move]], from: [f64; 3]) -> Vec<crate::cam::toolpath::Cut> {
    let cuts: Vec<crate::cam::toolpath::Cut> = lists.iter().enumerate().flat_map(|(t, m)| crate::cam::toolpath::cuts_of(m, t)).collect();
    if cuts.is_empty() {
        return cuts;
    }
    // Each cut's box seen from above.
    let boxes: Vec<([f64; 2], [f64; 2])> = cuts
        .iter()
        .map(|c| {
            let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
            for m in &c.moves {
                for k in 0..2 {
                    lo[k] = lo[k].min(m.p[k]);
                    hi[k] = hi[k].max(m.p[k]);
                }
            }
            (lo, hi)
        })
        .collect();
    // Overlapping boxes make one part: swept from left to right, so only neighbours are compared.
    let mut root: Vec<usize> = (0..cuts.len()).collect();
    fn find(root: &mut [usize], mut i: usize) -> usize {
        while root[i] != i {
            root[i] = root[root[i]];
            i = root[i];
        }
        i
    }
    let mut by_left: Vec<usize> = (0..cuts.len()).collect();
    by_left.sort_by(|a, b| boxes[*a].0[0].total_cmp(&boxes[*b].0[0]));
    let hair = 1e-9;
    for (n, &a) in by_left.iter().enumerate() {
        for &b in &by_left[n + 1..] {
            if boxes[b].0[0] > boxes[a].1[0] + hair {
                break;
            }
            let overlap_y = boxes[b].0[1] <= boxes[a].1[1] + hair && boxes[a].0[1] <= boxes[b].1[1] + hair;
            if overlap_y {
                let (ra, rb) = (find(&mut root, a), find(&mut root, b));
                if ra != rb {
                    root[ra.max(rb)] = ra.min(rb);
                }
            }
        }
    }
    let mut parts: Vec<Vec<usize>> = Vec::new();
    let mut part_of: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    for i in 0..cuts.len() {
        let r = find(&mut root, i);
        let k = *part_of.entry(r).or_insert_with(|| {
            parts.push(Vec::new());
            parts.len() - 1
        });
        parts[k].push(i);
    }
    // In each part: the list's order, then each toolpath's own order.
    for part in &mut parts {
        part.sort_by_key(|i| (cuts[*i].toolpath, cuts[*i].number));
    }
    let starts: Vec<[f64; 2]> = parts.iter().map(|p| xy(cuts[p[0]].moves[0].p)).collect();
    let ends: Vec<[f64; 2]> = parts.iter().map(|p| xy(cuts[p[p.len() - 1]].moves[cuts[p[p.len() - 1]].moves.len() - 1].p)).collect();
    let order = route(&starts, &ends, xy(from));
    let mut slots: Vec<Option<crate::cam::toolpath::Cut>> = cuts.into_iter().map(Some).collect();
    order.into_iter().flat_map(|k| parts[k].clone()).filter_map(|i| slots[i].take()).collect()
}

fn xy(p: [f64; 3]) -> [f64; 2] {
    [p[0], p[1]]
}

/// The order to visit places that are entered at `starts` and left at `ends`, beginning from
/// `from`, the travel between them as short as can be found: nearest first, then stretches turned
/// round or moved elsewhere while that shortens it.
pub(crate) fn route(starts: &[[f64; 2]], ends: &[[f64; 2]], from: [f64; 2]) -> Vec<usize> {
    let n = starts.len();
    let gap = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    let mut order: Vec<usize> = Vec::with_capacity(n);
    let mut left: Vec<usize> = (0..n).collect();
    let mut at = from;
    while !left.is_empty() {
        let k = (0..left.len()).min_by(|a, b| gap(at, starts[left[*a]]).total_cmp(&gap(at, starts[left[*b]]))).unwrap_or(0);
        let next = left.swap_remove(k);
        at = ends[next];
        order.push(next);
    }
    // Worth improving up to a few hundred places; past that nearest first is kept.
    if !(3..=MOST_PLACES_IMPROVED).contains(&n) {
        return order;
    }
    let cost = |o: &[usize]| {
        let (mut at, mut sum) = (from, 0.0);
        for k in o {
            sum += gap(at, starts[*k]);
            at = ends[*k];
        }
        sum
    };
    let mut best = cost(&order);
    for _ in 0..IMPROVING_ROUNDS {
        let mut better = false;
        // A stretch turned round.
        for i in 0..n - 1 {
            for j in i + 1..n {
                order[i..=j].reverse();
                let c = cost(&order);
                if c + crate::geom::SAME < best {
                    best = c;
                    better = true;
                } else {
                    order[i..=j].reverse();
                }
            }
        }
        // One place, or two or three in a row, moved elsewhere.
        for len in 1..=3usize.min(n - 1) {
            for i in 0..=n - len {
                for j in 0..=n - len {
                    if j == i {
                        continue;
                    }
                    let mut tried = order.clone();
                    let piece: Vec<usize> = tried.drain(i..i + len).collect();
                    let at = j.min(tried.len());
                    for (k, p) in piece.into_iter().enumerate() {
                        tried.insert(at + k, p);
                    }
                    let c = cost(&tried);
                    if c + crate::geom::SAME < best {
                        best = c;
                        order = tried;
                        better = true;
                    }
                }
            }
        }
        if !better {
            break;
        }
    }
    order
}

/// The most places whose route is improved beyond nearest first, and how many rounds it gets.
const MOST_PLACES_IMPROVED: usize = 120;
const IMPROVING_ROUNDS: usize = 6;

/// Whether two tools are the same cutter: kind, diameter, angle and units.
pub(crate) fn same_tool(a: &crate::cam::toolpath::Tool, b: &crate::cam::toolpath::Tool) -> bool {
    a.same_cutter(b)
}
