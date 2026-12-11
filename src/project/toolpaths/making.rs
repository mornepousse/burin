//! Making toolpaths: the settings a new one starts with, and the calculated ones put in the list.

use super::Toolpaths;
use crate::cam::toolpath::{blank_op, default_tools, Move, Op, OpKind, Tool};
use crate::model3d::relief;
use crate::project::{Job, Side, Toolpath, Units};
use std::sync::Arc;

impl Toolpaths {
    /// The settings a new toolpath starts with on `job`: one of these tools that suits it, and how
    /// deep.
    pub fn new_op(&self, kind: OpKind, tools: &[Tool], job: &Job) -> Op {
        let n = self.iter().filter(|t| t.op.kind == kind).count() + 1;
        let name = format!("{} {n}", kind.base_name());
        let metric = job.units == Units::Mm;
        let wanted = match kind {
            OpKind::VCarve | OpKind::Prism | OpKind::Chamfer | OpKind::Photo => relief::ToolKind::VBit,
            OpKind::Engrave => relief::ToolKind::Engraving,
            OpKind::Finish3D | OpKind::Texture | OpKind::Moulding | OpKind::Flute => relief::ToolKind::BallNose,
            OpKind::Drill => relief::ToolKind::Drill,
            _ => relief::ToolKind::EndMill,
        };
        let size = |t: &Tool| {
            let inch = t.in_units(false).dia;
            match kind {
                OpKind::Profile | OpKind::Rough3D | OpKind::Drill | OpKind::VCarve | OpKind::Prism | OpKind::Photo => {
                    (inch - 0.25).abs().min((inch - 1.25).abs() * if kind == OpKind::VCarve || kind == OpKind::Prism { 1.0 } else { 9.0 })
                }
                OpKind::Texture => (inch - 0.25).abs(),
                _ => (inch - 0.125).abs(),
            }
        };
        let tool = tools
            .iter()
            .filter(|t| t.kind == wanted)
            .min_by(|a, b| {
                let score = |t: &Tool| size(t) + if t.metric == metric { 0.0 } else { 100.0 };
                score(a).total_cmp(&score(b))
            })
            .or(tools.first())
            .map(|t| t.in_units(metric))
            .unwrap_or_else(|| default_tools()[0].in_units(metric));
        let depth = match kind {
            OpKind::VCarve | OpKind::Flute => job.thickness * 0.2,
            OpKind::Engrave => 0.0,
            // Grooves about 2 mm deep at the darkest: fine enough to draw a picture.
            OpKind::Photo => {
                if metric {
                    2.0
                } else {
                    0.08
                }
            }
            OpKind::Pocket => job.thickness * 0.5,
            _ => job.thickness,
        };
        blank_op(kind, name, tool, depth, Vec::new())
    }

    /// Puts newly calculated toolpaths in the list, in place of the one edited if any. Where the
    /// last of them is.
    pub fn keep_calculated(&mut self, results: Vec<(Op, Arc<Vec<Move>>)>, editing: Option<usize>, side: Side) -> usize {
        let mut index = editing.unwrap_or(self.len());
        if let Some(i) = editing {
            let old = self.remove(i);
            // Its clearing toolpaths, just above it, are made again with it: the old ones go.
            // Named in either language: the one shown now, or English from a file made in it.
            let shown = tf!("{} [Clear]", old.op.name);
            // "Name [Tool" in the language shown: the text up to the step's number.
            let full = tf!("{} [Tool {}: {}]", old.op.name, 1, "\u{1}");
            let tools = full.rfind(" 1").map_or(String::new(), |at| full[..at].to_string());
            let prefixes =
                [shown.trim_end_matches(']').to_string(), format!("{} [Clear", old.op.name), tools, format!("{} [Tool", old.op.name)];
            let clearing = |name: &str| prefixes.iter().any(|p| name.starts_with(p.as_str()));
            while index > 0 && clearing(&self[index - 1].op.name) && self[index - 1].sheet == old.sheet {
                self.remove(index - 1);
                index -= 1;
            }
        }
        for (o, moves) in results {
            let color = self.next_colour();
            self.insert(
                index,
                Toolpath {
                    group: None,
                    op: o,
                    visible: true,
                    color,
                    moves,
                    kept_moves: None,
                    kept_steps: None,
                    face: side.face,
                    sheet: side.sheet,
                },
            );
            index += 1;
        }
        index - 1
    }
}
