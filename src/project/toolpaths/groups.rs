//! Groups of toolpaths: listed together under a name, the toolpaths of a group next to each other
//! and all with the same tool.

use crate::cam::toolpath::Tool;
use crate::project::{Doc, Toolpath};

impl Doc {
    /// The groups of the toolpaths on the side being worked on, in list order.
    pub fn toolpath_groups(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for t in self.toolpaths.iter().filter(|t| self.side().has_toolpath(t)) {
            if let Some(g) = &t.group {
                if !out.contains(g) {
                    out.push(g.clone());
                }
            }
        }
        out
    }

    /// The first free group name, stopping at 99.
    pub fn next_toolpath_group_name(&self) -> String {
        let named = |n: u32| tf!("Group {}", n);
        (1..100)
            .map(named)
            .find(|name| !self.toolpaths.iter().any(|t| t.group.as_deref() == Some(name.as_str())))
            .unwrap_or_else(|| named(99))
    }

    pub fn toolpaths_in_group(&self, name: &str) -> Vec<usize> {
        (0..self.toolpaths.len())
            .filter(|i| self.side().has_toolpath(&self.toolpaths[*i]) && self.toolpaths[*i].group.as_deref() == Some(name))
            .collect()
    }

    /// The tool of a group: its first toolpath's (but `leaving`'s, which is on its way out).
    pub fn group_tool(&self, name: &str, leaving: Option<usize>) -> Option<Tool> {
        self.toolpaths_in_group(name).into_iter().find(|i| Some(*i) != leaving).map(|i| self.toolpaths[i].op.tool.clone())
    }

    /// Whether toolpath `i` can go in group `name`: a group's toolpaths all use the same tool.
    pub fn fits_group(&self, i: usize, name: &str) -> bool {
        let Some(t) = self.toolpaths.get(i) else { return false };
        self.group_tool(name, Some(i)).is_none_or(|tool| tool.same_cutter(&t.op.tool))
    }

    /// Whether the visible toolpaths of this side all use the same tool, so they can be grouped.
    pub fn visible_share_a_tool(&self) -> bool {
        let mut tools = self.toolpaths.iter().filter(|t| t.visible && self.side().has_toolpath(t)).map(|t| &t.op.tool);
        let Some(first) = tools.next() else { return false };
        tools.all(|t| first.same_cutter(t))
    }

    /// Brings each group's toolpaths together, where its first one is, keeping their order.
    pub fn tidy_toolpath_groups(&mut self) {
        let list = std::mem::take(&mut self.toolpaths);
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
        self.toolpaths = out;
    }

    /// Puts toolpath `i` in group `name` (a new group when None), at the end of that group. Where
    /// it is now.
    pub fn put_in_group(&mut self, i: usize, name: Option<String>) -> usize {
        let name = name.unwrap_or_else(|| self.next_toolpath_group_name());
        let mut t = self.toolpaths.remove(i);
        t.group = Some(name.clone());
        let (sheet, face) = (t.sheet, t.face);
        let after = self
            .toolpaths
            .iter()
            .rposition(|u| u.group.as_ref() == Some(&name) && u.sheet == sheet && u.face == face)
            .map_or(i.min(self.toolpaths.len()), |k| k + 1);
        self.toolpaths.insert(after, t);
        after
    }

    /// Takes toolpath `i` out of its group, just after the group. Where it is now.
    pub fn take_out_of_group(&mut self, i: usize) -> usize {
        let mut t = self.toolpaths.remove(i);
        let name = t.group.take();
        let (sheet, face) = (t.sheet, t.face);
        let after = self
            .toolpaths
            .iter()
            .rposition(|u| u.group.as_ref() == name.as_ref() && u.sheet == sheet && u.face == face)
            .map_or(i.min(self.toolpaths.len()), |k| k + 1);
        self.toolpaths.insert(after, t);
        after
    }

    /// Takes a group apart: its toolpaths stay, in none.
    pub fn ungroup_toolpaths(&mut self, name: &str) {
        self.optimized_groups.retain(|g| g != name);
        for i in self.toolpaths_in_group(name) {
            self.toolpaths[i].group = None;
        }
    }

    /// Gives a group another name. Joining a group already called that, it goes in with it.
    pub fn rename_toolpath_group(&mut self, old: &str, new: &str) {
        for i in self.toolpaths_in_group(old) {
            self.toolpaths[i].group = Some(new.to_string());
        }
        if self.group_optimized(old) {
            self.optimized_groups.retain(|g| g != old);
            if !self.group_optimized(new) {
                self.optimized_groups.push(new.to_string());
            }
        }
    }

    /// Whether a group is cut as one run in the machine file.
    pub fn group_optimized(&self, name: &str) -> bool {
        self.optimized_groups.iter().any(|g| g == name)
    }
}
