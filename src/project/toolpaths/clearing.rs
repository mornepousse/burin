//! Larger tools that clear the area before a toolpath's own tool.

use crate::cam::toolpath::{self, OpKind};
use crate::project::{Job, Units};
use std::sync::Arc;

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

/// When a V-Carve with a flat depth and a clearing tool comes with a clearing toolpath that
/// cuts nothing (the first of `made`), takes that toolpath out and says why:
/// the depth the carving reached, below its start depth, is compared with the
/// flat depth. Reached: the flats are all too narrow for the clearing tool. Not reached: the
/// flat depth is never got to, with both depths, to 3 decimals in millimetres and 4 in inches.
pub fn empty_flat_clearing(job: &Job, form: &toolpath::Op, made: &mut Vec<(toolpath::Op, Arc<Vec<toolpath::Move>>)>) -> Option<String> {
    if form.kind != toolpath::OpKind::VCarve || form.clearance_tool.is_none() || form.flat_depth <= 0.0 || made.len() < 2 {
        return None;
    }
    let cuts = |moves: &[toolpath::Move]| moves.iter().any(|m| !m.rapid && m.p[2] < -1e-9);
    if cuts(&made[0].1) {
        return None;
    }
    made.remove(0);
    let reached = toolpath::deepest_move(&made[0].1) - form.start_depth;
    let unit = job.unit();
    let places = if job.units == Units::Mm { 3 } else { 4 };
    let show = |v: f64| format!("{v:.places$} {unit}");
    Some(if form.flat_depth <= reached + crate::geometry::geom::SAME {
        tf!("No flat area is wide enough for the clearing tool, so it has nothing to cut. The carving tool reaches the flat depth on its own ({}); try a smaller clearing tool.", show(form.flat_depth))
    } else {
        tf!("The carving never gets down to the flat depth ({}): it goes {} deep at most, so the clearing tool has nothing to cut. Try a smaller flat depth.", show(form.flat_depth), show(reached.max(0.0)))
    })
}
