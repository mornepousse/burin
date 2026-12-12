//! Machining the 3D model: roughing, finishing, and what a smaller tool still has to take.

use super::*;
use model_cut::*;

mod model_cut;

pub(super) fn machine_model(e: &mut Emit, op: &Op, surface: &Grid, top: f64, job: &JobSize) {
    let Some(cut) = ModelCut::new(op, surface, top, job) else { return };
    // Rest machining works in rows, which can stop and start where there is something left.
    let offset_strategy = op.kind == OpKind::Finish3D && !op.raster && !cut.rest;
    if op.kind == OpKind::Rough3D && op.profile_pass == ProfilePass::First && !cut.rest {
        cut.boundary_ring(e);
    }
    let depth_first = op.kind == OpKind::Rough3D && op.z_level && op.depth_first && cut.levels.len() > 1 && !offset_strategy;
    for li in 0..cut.levels.len() {
        // Only the last level is None, so the one above any level is a height.
        let above = if li == 0 { top.max(0.0) } else { cut.levels[li - 1].unwrap_or(top.max(0.0)) };
        if offset_strategy {
            cut.offset_rings(e);
            continue;
        }
        if depth_first {
            break;
        }
        cut.rows_at(e, li, above, None);
    }
    if depth_first {
        cut.depth_first(e);
    }
    if op.kind == OpKind::Rough3D && op.profile_pass == ProfilePass::Last && !cut.rest {
        cut.boundary_ring(e);
    }
}

/// Where 3D finishing with `tool` still has something to take after `before`, a larger tool:
/// cells where the smaller tool's tip goes deeper than the larger one's by more than 1% of its
/// diameter, grown by its radius so the passes run into what was finished already.
///
/// `floor`: how deep both of them go at most, for roughing at that level.
fn rest_cells(theirs: &Grid, tip: &Grid, tool: &Tool, floor: f32) -> Vec<bool> {
    let tol = (tool.dia * 0.01).max(tip.cell * 0.05);
    let left = |mine: f32, theirs: f32| (theirs.max(floor) - mine.max(floor)) as f64 > tol;
    let mark: Vec<bool> = tip.data.iter().zip(&theirs.data).map(|(mine, theirs)| left(*mine, *theirs)).collect();
    grow_marks(&mark, tip.nx, tip.ny, (tool.dia / 2.0 / tip.cell).ceil() as usize)
}
