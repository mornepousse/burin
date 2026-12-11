//! Groups of toolpaths: listed together under a name, the toolpaths of a group next to each other
//! and all with the same tool.

use super::Toolpaths;
use crate::cam::toolpath::Tool;
use crate::project::{Side, Toolpath};

/// The groups of the toolpaths on the side being worked on, to read.
#[derive(Clone, Copy)]
pub struct ToolpathGroups<'a> {
    pub(in crate::project) toolpaths: &'a [Toolpath],
    /// The groups cut as one run in the machine file.
    pub(in crate::project) optimized: &'a [String],
    pub(in crate::project) side: Side,
}

impl ToolpathGroups<'_> {
    /// Their names, in list order.
    pub fn names(self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for t in self.toolpaths.iter().filter(|t| self.side.has_toolpath(t)) {
            if let Some(g) = &t.group {
                if !out.contains(g) {
                    out.push(g.clone());
                }
            }
        }
        out
    }

    /// The first free group name, stopping at 99.
    pub fn next_name(self) -> String {
        let named = |n: u32| tf!("Group {}", n);
        (1..100)
            .map(named)
            .find(|name| !self.toolpaths.iter().any(|t| t.group.as_deref() == Some(name.as_str())))
            .unwrap_or_else(|| named(99))
    }

    pub fn toolpaths_of(self, name: &str) -> Vec<usize> {
        (0..self.toolpaths.len())
            .filter(|i| self.side.has_toolpath(&self.toolpaths[*i]) && self.toolpaths[*i].group.as_deref() == Some(name))
            .collect()
    }

    /// The tool of a group: its first toolpath's (but `leaving`'s, which is on its way out).
    pub fn tool(self, name: &str, leaving: Option<usize>) -> Option<Tool> {
        self.toolpaths_of(name).into_iter().find(|i| Some(*i) != leaving).map(|i| self.toolpaths[i].op.tool.clone())
    }

    /// Whether toolpath `i` can go in group `name`: a group's toolpaths all use the same tool.
    pub fn fits(self, i: usize, name: &str) -> bool {
        let Some(t) = self.toolpaths.get(i) else { return false };
        self.tool(name, Some(i)).is_none_or(|tool| tool.same_cutter(&t.op.tool))
    }

    /// Whether the visible toolpaths of this side all use the same tool, so they can be grouped.
    pub fn visible_share_a_tool(self) -> bool {
        let mut tools = self.toolpaths.iter().filter(|t| t.visible && self.side.has_toolpath(t)).map(|t| &t.op.tool);
        let Some(first) = tools.next() else { return false };
        tools.all(|t| first.same_cutter(t))
    }

    /// Whether a group is cut as one run in the machine file.
    pub fn is_optimized(self, name: &str) -> bool {
        self.optimized.iter().any(|g| g == name)
    }
}

/// The groups of the toolpaths, to change.
pub struct ToolpathGroupsMut<'a> {
    pub(in crate::project) toolpaths: &'a mut Toolpaths,
    pub(in crate::project) optimized: &'a mut Vec<String>,
    pub(in crate::project) side: Side,
}

impl ToolpathGroupsMut<'_> {
    fn read(&self) -> ToolpathGroups<'_> {
        ToolpathGroups { toolpaths: self.toolpaths, optimized: self.optimized, side: self.side }
    }

    /// Brings each group's toolpaths together, where its first one is, keeping their order.
    pub fn tidy(&mut self) {
        let list = std::mem::take(&mut **self.toolpaths);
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
        **self.toolpaths = out;
    }

    /// Puts toolpath `i` in group `name` (a new group when None), at the end of that group. Where
    /// it is now.
    pub fn put_in(&mut self, i: usize, name: Option<String>) -> usize {
        let name = name.unwrap_or_else(|| self.read().next_name());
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
    pub fn take_out(&mut self, i: usize) -> usize {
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
    pub fn take_apart(&mut self, name: &str) {
        self.optimized.retain(|g| g != name);
        for i in self.read().toolpaths_of(name) {
            self.toolpaths[i].group = None;
        }
    }

    /// Gives a group another name. Joining a group already called that, it goes in with it.
    pub fn rename(&mut self, old: &str, new: &str) {
        for i in self.read().toolpaths_of(old) {
            self.toolpaths[i].group = Some(new.to_string());
        }
        if self.read().is_optimized(old) {
            self.optimized.retain(|g| g != old);
            if !self.read().is_optimized(new) {
                self.optimized.push(new.to_string());
            }
        }
    }

    /// Cuts a group as one run in the machine file, or not.
    pub fn set_optimized(&mut self, name: &str, on: bool) {
        if on {
            self.optimized.push(name.to_string());
        } else {
            self.optimized.retain(|g| g != name);
        }
    }

    /// Takes a group away with its toolpaths.
    pub fn remove(&mut self, name: &str) {
        let members = self.read().toolpaths_of(name);
        self.optimized.retain(|g| g != name);
        for i in members.iter().rev() {
            self.toolpaths.remove(*i);
        }
    }
}
