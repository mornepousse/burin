//! Toolpath groups: toolpaths listed together under a name, folded away, shown or hidden together,
//! renamed, taken apart or deleted together. A group's toolpaths are kept next to each other in the
//! list, which is also the order they are cut in.

use crate::i18n::tr;
use crate::project::Toolpath;
use crate::ui::app::*;

mod header;
mod optimized;
mod route;

#[cfg(test)]
pub(crate) use route::route;

/// Where a toolpath dragged in the list was dropped.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum TpDrop {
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
    fn toolpath_groups(&self) -> Vec<String> {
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
    pub(super) fn tidy_toolpath_groups(&mut self) {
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
    fn group_tool(&self, name: &str, leaving: Option<usize>) -> Option<crate::cam::toolpath::Tool> {
        self.group_members(name).into_iter().find(|i| Some(*i) != leaving).map(|i| self.doc.toolpaths[i].op.tool.clone())
    }

    /// Whether toolpath `i` can go in group `name`: a group's toolpaths all use the same tool.
    pub(crate) fn fits_group(&self, i: usize, name: &str) -> bool {
        let Some(t) = self.doc.toolpaths.get(i) else { return false };
        self.group_tool(name, Some(i)).is_none_or(|tool| tool.same_cutter(&t.op.tool))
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
        tools.all(|t| first.same_cutter(t))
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
        self.status = tn!(chosen.len(), "{} toolpath grouped in {}.", "{} toolpaths grouped in {}.", chosen.len(), name);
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
            if !a.same_cutter(&b) {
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
        self.status = tn!(members.len(), "{} deleted with its {} toolpath.", "{} deleted with its {} toolpaths.", name, members.len());
    }
}
