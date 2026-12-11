//! Larger tools that clear the area before a toolpath's own tool.

use crate::cam::toolpath::{self, OpKind};

/// The toolpaths that clear the area before a toolpath's own tool, one for each larger tool.
pub fn clearing_ops(op: &toolpath::Op, thickness: f64) -> Vec<toolpath::Op> {
    // Larger tools clear the area first, each in a path of its own: the largest wherever it
    // reaches, each smaller one only where the one before it couldn't, and the toolpath's own
    // tool last, only where the smallest of them couldn't.
    let chain = if matches!(op.kind, OpKind::Pocket | OpKind::VCarve) || op.kind.uses_model() { op.clearing_chain() } else { Vec::new() };
    // The clearing tool goes as deep as the carving does: the flat depth, held to the material.
    let (flat, _) = toolpath::carve_limit(op, thickness);
    chain
        .iter()
        .enumerate()
        .map(|(k, tool)| {
            let mut first = (*op).clone();
            first.clearance_tool = None;
            first.more_clearance.clear();
            first.name = if op.kind.uses_model() {
                tf!("{} [Tool {}: {}]", op.name, k + 1, tool.name)
            } else if chain.len() == 1 {
                tf!("{} [Clear: {}]", op.name, tool.name)
            } else {
                tf!("{} [Clear {}: {}]", op.name, k + 1, tool.name)
            };
            if op.kind == OpKind::VCarve {
                let half = (op.tool.angle.to_radians() / 2.0).tan();
                first.kind = OpKind::Pocket;
                first.start_depth = op.start_depth;
                first.cut_depth = op.start_depth + flat;
                first.allowance = flat * half;
            }
            if k > 0 {
                first.rest_only = true;
                first.clearance_tool = Some(chain[k - 1].clone());
            }
            first.tool = tool.clone();
            first
        })
        .collect()
}
