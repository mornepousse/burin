//! Toolpath groups: toolpaths listed together under a name, folded away, shown or hidden together,
//! renamed, taken apart or deleted together. A group's toolpaths are kept next to each other in the
//! list, which is also the order they are cut in.

use crate::i18n::tr;
use crate::ui::app::*;

mod header;
mod optimized;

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
        if src >= self.work.doc.toolpaths.len() {
            return;
        }
        match drop {
            TpDrop::Group(name) => {
                if self.work.doc.toolpaths[src].group.as_deref() != Some(name.as_str()) {
                    self.put_in_group(src, Some(name));
                }
            }
            TpDrop::Row { target, after } => {
                if target == src || target >= self.work.doc.toolpaths.len() {
                    return;
                }
                let group = self.work.doc.toolpaths[target].group.clone();
                // Among a group's toolpaths only one with the group's tool can go.
                if let Some(g) = &group {
                    if !self.work.doc.toolpath_groups().fits(src, g) {
                        self.refuse_group(src, g);
                        return;
                    }
                }
                self.work.checkpoint();
                let mut t = self.work.doc.toolpaths.remove(src);
                let target = if src < target { target - 1 } else { target };
                let at = (target + usize::from(after)).min(self.work.doc.toolpaths.len());
                t.group = group;
                let name = t.op.name.clone();
                self.work.doc.toolpaths.insert(at, t);
                self.work.selection.toolpath = Some(at);
                self.tidy_toolpath_groups();
                self.work.notices.status = tf!("{} moved.", name);
            }
            TpDrop::End => {
                self.work.checkpoint();
                let mut t = self.work.doc.toolpaths.remove(src);
                t.group = None;
                self.work.doc.toolpaths.push(t);
                self.work.selection.toolpath = Some(self.work.doc.toolpaths.len() - 1);
                self.tidy_toolpath_groups();
            }
        }
        self.model3d.reset_preview();
    }

    /// Brings each group's toolpaths together, where its first one is, keeping their order.
    pub(super) fn tidy_toolpath_groups(&mut self) {
        let selected = self.work.selection.toolpath.map(|i| self.work.doc.toolpaths[i].op.name.clone());
        self.work.doc.toolpath_groups_mut().tidy();
        if let Some(name) = selected {
            self.work.selection.toolpath = self.work.doc.toolpaths.iter().position(|t| t.op.name == name).or(self.work.selection.toolpath);
        }
    }

    fn refuse_group(&mut self, i: usize, name: &str) {
        let tool = self.work.doc.toolpath_groups().tool(name, Some(i)).map(|t| t.name).unwrap_or_default();
        let own = self.work.doc.toolpaths.get(i).map(|t| t.op.tool.name.clone()).unwrap_or_default();
        self.work.notices.status = tf!(
            "{} uses {}, and the toolpaths of {} use {}: a group holds toolpaths with the same tool only.",
            self.work.doc.toolpaths.get(i).map(|t| t.op.name.clone()).unwrap_or_default(),
            own,
            name,
            tool
        );
    }

    /// Puts the visible toolpaths of this side in a new group.
    pub(crate) fn group_visible_toolpaths(&mut self) {
        let chosen: Vec<usize> = (0..self.work.doc.toolpaths.len())
            .filter(|i| self.work.doc.toolpaths[*i].visible && self.work.doc.side().has_toolpath(&self.work.doc.toolpaths[*i]))
            .collect();
        if chosen.is_empty() {
            self.work.notices.status = tr("No visible toolpaths!").into();
            return;
        }
        if !self.work.doc.toolpath_groups().visible_share_a_tool() {
            let mut tools: Vec<String> = Vec::new();
            for i in &chosen {
                let name = self.work.doc.toolpaths[*i].op.tool.name.clone();
                if !tools.contains(&name) {
                    tools.push(name);
                }
            }
            self.work.notices.message = Some(tf!("A group holds toolpaths with the same tool only, and the visible ones use several:\n\n{}\n\nShow only those of one tool, then group them.", tools.join("\n")));
            return;
        }
        self.work.checkpoint();
        let name = self.work.doc.toolpath_groups().next_name();
        for i in &chosen {
            self.work.doc.toolpaths[*i].group = Some(name.clone());
        }
        self.tidy_toolpath_groups();
        self.work.notices.status = tn!(chosen.len(), "{} toolpath grouped in {}.", "{} toolpaths grouped in {}.", chosen.len(), name);
    }

    /// Puts toolpath `i` in group `name` (a new group when None), at the end of that group.
    pub(crate) fn put_in_group(&mut self, i: usize, name: Option<String>) {
        if i >= self.work.doc.toolpaths.len() {
            return;
        }
        if let Some(g) = &name {
            if !self.work.doc.toolpath_groups().fits(i, g) {
                self.refuse_group(i, g);
                return;
            }
        }
        self.work.checkpoint();
        self.work.selection.toolpath = Some(self.work.doc.toolpath_groups_mut().put_in(i, name));
    }

    /// Takes toolpath `i` out of its group, just after the group.
    pub(crate) fn take_out_of_group(&mut self, i: usize) {
        if self.work.doc.toolpaths.get(i).is_none_or(|t| t.group.is_none()) {
            return;
        }
        self.work.checkpoint();
        self.work.selection.toolpath = Some(self.work.doc.toolpath_groups_mut().take_out(i));
    }

    pub(crate) fn ungroup_toolpaths(&mut self, name: &str) {
        self.work.checkpoint();
        self.work.doc.toolpath_groups_mut().take_apart(name);
    }

    pub(crate) fn rename_toolpath_group(&mut self, old: &str, new: &str) {
        let new = new.trim();
        if new.is_empty() || new == old {
            return;
        }
        // Renamed as another group, it joins it: only with the same tool.
        if let (Some(a), Some(b)) = (self.work.doc.toolpath_groups().tool(old, None), self.work.doc.toolpath_groups().tool(new, None)) {
            if !a.same_cutter(&b) {
                self.work.notices.status =
                    tf!("{} already holds toolpaths with another tool: a group holds toolpaths with the same tool only.", new);
                return;
            }
        }
        self.work.checkpoint();
        self.work.doc.toolpath_groups_mut().rename(old, new);
        if let Some(f) = self.machining.tp_list.folded.iter_mut().find(|f| *f == old) {
            *f = new.to_string();
        }
        self.tidy_toolpath_groups();
    }

    pub(crate) fn delete_toolpath_group(&mut self, name: &str) {
        let members = self.work.doc.toolpath_groups().toolpaths_of(name);
        if members.is_empty() {
            return;
        }
        self.work.checkpoint();
        self.work.doc.toolpath_groups_mut().remove(name);
        self.work.selection.toolpath = (!self.work.doc.toolpaths.is_empty()).then(|| members[0].min(self.work.doc.toolpaths.len() - 1));
        self.model3d.reset_preview();
        self.work.notices.status =
            tn!(members.len(), "{} deleted with its {} toolpath.", "{} deleted with its {} toolpaths.", name, members.len());
    }
}
