//! The tools read from a file, and those left out, until they join a tool list.

use super::types::LeftOutTool;
use burin_cam::toolpath::Tool;
use std::collections::BTreeMap;

/// The tools a file holds that Burin can cut with, and how many were left out, and why.
#[derive(Clone, Debug, Default)]
pub struct ToolsRead {
    tools: Vec<Tool>,
    left_out: BTreeMap<LeftOutTool, usize>,
}

impl ToolsRead {
    pub(super) fn new(tools: Vec<Tool>, left_out: Vec<LeftOutTool>) -> Self {
        let mut read = ToolsRead { tools, left_out: BTreeMap::new() };
        for why in left_out {
            read.leave_out(why);
        }
        read
    }

    pub fn tools(&self) -> &[Tool] {
        &self.tools
    }

    /// How many were left out for this reason.
    pub fn left_out(&self, why: LeftOutTool) -> usize {
        self.left_out.get(&why).copied().unwrap_or(0)
    }

    /// Adds the tools to a list, each as a new row, but for a cutter (kind, diameter, angle) the
    /// list has already; one without a number takes the next free one. Says what came in.
    pub fn add_to(&mut self, list: &mut Vec<Tool>) -> String {
        let mut added = 0;
        for mut tool in std::mem::take(&mut self.tools) {
            if list.iter().any(|t| tool.in_units(t.metric).same_cutter(t)) {
                self.leave_out(LeftOutTool::AlreadyThere);
                continue;
            }
            if tool.number == 0 {
                tool.number = list.iter().map(|t| t.number).max().unwrap_or(0) + 1;
            }
            tool.id = 0;
            list.push(tool);
            added += 1;
        }
        self.sentence(added)
    }

    fn leave_out(&mut self, why: LeftOutTool) {
        *self.left_out.entry(why).or_default() += 1;
    }

    /// How many tools came in, and how many were left out, and why.
    fn sentence(&self, added: usize) -> String {
        let mut said = tn!(added, "{} tool came in.", "{} tools came in.", added);
        if !self.left_out.is_empty() {
            let reasons: Vec<String> = self.left_out.iter().map(|(why, n)| reason(*why, *n)).collect();
            said += " ";
            said += &tf!("Left out: {}.", reasons.join(", "));
        }
        said
    }
}

/// How many were left out for one reason, in words.
fn reason(why: LeftOutTool, n: usize) -> String {
    match why {
        LeftOutTool::AlreadyThere => tn!(n, "{} already in the list", "{} already in the list", n),
        LeftOutTool::NoDiameter => tn!(n, "{} without a usable diameter", "{} without a usable diameter", n),
        LeftOutTool::NoAngle => {
            tn!(n, "{} V-bit or engraving tool without its angle", "{} V-bits or engraving tools without their angle", n)
        }
        LeftOutTool::UnknownKind => tn!(n, "{} of a kind Burin doesn't cut with", "{} of kinds Burin doesn't cut with", n),
    }
}
