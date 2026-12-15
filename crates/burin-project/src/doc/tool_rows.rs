//! The project's tool list is where its tools are. Each row has its own number, and a toolpath's
//! tool is a row of the list by that number: there is one tool, not a copy in each toolpath. A
//! change to a row is a change for every toolpath using it, and those are worked out again.

use super::Doc;
use burin_cam::toolpath::{Op, Tool};

/// Two tools set the same way, whatever their rows' numbers and names.
fn same_settings(a: &Tool, b: &Tool) -> bool {
    let bare = |t: &Tool| Tool { id: 0, name: String::new(), ..t.clone() };
    bare(a) == bare(b)
}

/// Two tools that cut the same: what a toolpath is worked out from, leaving out its words.
fn cuts_alike(a: &Tool, b: &Tool) -> bool {
    let bare = |t: &Tool| Tool {
        id: 0,
        name: String::new(),
        notes: String::new(),
        group: String::new(),
        name_format: String::new(),
        name_values: String::new(),
        ..t.clone()
    };
    bare(a) == bare(b)
}

/// A toolpath's tools: its own, then its clearing tools.
fn tools_of(op: &Op) -> Vec<Tool> {
    std::iter::once(op.tool.clone()).chain(op.clearance_tool.clone()).chain(op.more_clearance.iter().cloned()).collect()
}

fn put_tools(op: &mut Op, tools: Vec<Tool>) {
    let mut tools = tools.into_iter();
    if let Some(t) = tools.next() {
        op.tool = t;
    }
    if op.clearance_tool.is_some() {
        op.clearance_tool = tools.next();
    }
    op.more_clearance = tools.collect();
}

impl Doc {
    fn metric(&self) -> bool {
        self.job.units == crate::Units::Mm
    }

    /// Gives a number to each row without one, and a new one to a row repeating another's (a row
    /// just duplicated in the list): the first keeps it.
    pub(super) fn number_tool_rows(&mut self) {
        let mut next = self.tools.iter().map(|t| t.id).max().unwrap_or(0);
        let mut seen = Vec::with_capacity(self.tools.len());
        for t in &mut self.tools {
            if t.id == 0 || seen.contains(&t.id) {
                next += 1;
                t.id = next;
            }
            seen.push(t.id);
        }
    }

    /// The row a toolpath's tool is: its own by number; else, for a tool in no list yet (an older
    /// project, a tool made by a form), the row set exactly like it; else a new row of its own,
    /// named after the toolpath when its name is taken, so that the difference shows.
    fn row_for(&mut self, tool: &Tool, toolpath: &str) -> usize {
        if let Some(r) = self.tools.iter().position(|r| tool.id != 0 && r.id == tool.id) {
            return r;
        }
        let metric = self.metric();
        if let Some(r) = self.tools.iter().position(|r| same_settings(&r.in_units(metric), tool)) {
            return r;
        }
        let mut row = tool.clone();
        let shown = if row.name.is_empty() { row.label() } else { row.name.trim_end_matches(char::from(0)).to_string() };
        if self.tools.iter().any(|r| r.name == shown || r.name.is_empty() && r.label() == shown) {
            row.name = format!("{shown} — {toolpath}");
        }
        row.id = if tool.id != 0 { tool.id } else { self.tools.iter().map(|t| t.id).max().unwrap_or(0) + 1 };
        self.tools.push(row);
        self.tools.len() - 1
    }

    /// Every toolpath's tools as their rows are now: the toolpaths whose tools changed, to be
    /// worked out again. Tools in no list yet find their row first. Toolpaths read from another
    /// program's file or merged keep their tools, since they can't be worked out again.
    pub fn follow_tool_rows(&mut self) -> Vec<usize> {
        self.number_tool_rows();
        let metric = self.metric();
        let mut changed = Vec::new();
        for i in 0..self.toolpaths.len() {
            let op = &self.toolpaths[i].op;
            if op.imported || op.merged {
                continue;
            }
            let (name, mut tools) = (op.name.clone(), tools_of(op));
            let (mut moved, mut renumbered) = (false, false);
            for tool in &mut tools {
                let row = self.row_for(tool, &name);
                let wanted = self.tools[row].in_units(metric);
                if *tool != wanted {
                    moved |= !cuts_alike(tool, &wanted);
                    renumbered = true;
                    *tool = wanted;
                }
            }
            if renumbered {
                put_tools(&mut self.toolpaths[i].op, tools);
            }
            if moved {
                changed.push(i);
            }
        }
        changed
    }

    /// The tools a toolpath's form set become their rows, as typed, for every toolpath using them.
    pub fn tools_to_rows(&mut self, op: &Op) {
        let metric = self.metric();
        for tool in tools_of(op) {
            if let Some(row) = self.tools.iter_mut().find(|r| tool.id != 0 && r.id == tool.id) {
                if !same_settings(&row.in_units(metric), &tool) {
                    *row = Tool { name: if tool.name.is_empty() { row.name.clone() } else { tool.name.clone() }, ..tool };
                }
            }
        }
    }

    /// How many toolpaths use this row of the tool list.
    pub fn toolpaths_using(&self, id: u64) -> usize {
        self.toolpaths.iter().filter(|t| tools_of(&t.op).iter().any(|tool| tool.id == id)).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use burin_cam::toolpath::{blank_op, OpKind};

    fn doc_with(tools: &[Tool]) -> Doc {
        let mut doc = Doc::default();
        for (k, tool) in tools.iter().enumerate() {
            let op = blank_op(OpKind::Profile, format!("Profile {}", k + 1), tool.clone(), 0.1, Vec::new());
            doc.toolpaths.push(crate::Toolpath::new(op, [0, 0, 0], 0, 0));
        }
        doc
    }

    #[test]
    fn copies_of_a_row_find_it_and_one_set_otherwise_gets_its_own_row() {
        let mut doc = Doc::default();
        let metric = doc.metric();
        // As in a project written before tools had rows: the toolpaths' tools have no row number.
        let row = Tool { id: 0, ..doc.tools[0].in_units(metric) };
        let mut slower = row.clone();
        slower.feed /= 2.0;
        let mut d = doc_with(&[row.clone(), row.clone(), slower.clone()]);
        d.tools = std::mem::take(&mut doc.tools);
        let rows = d.tools.len();
        assert!(d.follow_tool_rows().is_empty(), "nothing to work out again: the tools stay as they were");
        let ids: Vec<u64> = d.toolpaths.iter().map(|t| t.op.tool.id).collect();
        assert!(ids.iter().all(|id| *id != 0));
        assert_eq!(ids[0], ids[1], "two copies of one row are that row");
        assert_ne!(ids[0], ids[2]);
        assert_eq!(d.tools.len(), rows + 1, "the slower copy is a row of its own, in the list");
        let own = d.tools.last().unwrap();
        assert!(own.name.contains("Profile 3"), "named after its toolpath: {}", own.name);
        assert_eq!(d.toolpaths_using(ids[0]), 2);
    }

    #[test]
    fn a_row_changed_changes_every_toolpath_using_it() {
        let start = Doc::default();
        let row = start.tools[0].in_units(start.metric());
        let other = start.tools[1].in_units(start.metric());
        let mut d = doc_with(&[row.clone(), row, other]);
        d.tools = start.tools;
        let _ = d.follow_tool_rows();
        let id = d.toolpaths[0].op.tool.id;
        let r = d.tools.iter().position(|t| t.id == id).unwrap();
        d.tools[r].rpm += 1000.0;
        let changed = d.follow_tool_rows();
        assert_eq!(changed, [0, 1]);
        assert!(d.toolpaths[0].op.tool.rpm == d.tools[r].rpm && d.toolpaths[1].op.tool.rpm == d.tools[r].rpm);
        // From a toolpath's form: the row takes it, then the others follow.
        let mut op = d.toolpaths[1].op.clone();
        op.tool.feed = 123.0;
        d.tools_to_rows(&op);
        assert_eq!(d.tools[r].feed, 123.0);
        assert_eq!(d.follow_tool_rows(), [0, 1]);
        // A row duplicated in the list is another tool, with its own number.
        let copy = d.tools[r].clone();
        d.tools.insert(r + 1, copy);
        let _ = d.follow_tool_rows();
        assert_ne!(d.tools[r].id, d.tools[r + 1].id);
        assert_eq!(d.toolpaths[0].op.tool.id, d.tools[r].id, "the toolpaths stay with the first");
    }
}
