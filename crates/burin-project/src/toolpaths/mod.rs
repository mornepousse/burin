//! The project's toolpaths together: groups of them, the order they are cut in, which are behind
//! their shapes, and what there is to say before they are cut.

use super::list::works_as_a_list;
use crate::{Job, Toolpath};
use burin_base::formula;
use burin_cam::toolpath::{self, Op};
use serde::{Deserialize, Serialize};

mod array;
mod checks;
mod clearing;
mod following;
mod groups;
mod making;
mod merging;
mod no_go;
mod optimized;
mod route;

pub use array::{ArrayGrid, MOST_ROWS_OR_COLUMNS};
pub use checks::{check_codes, check_left_out, check_pieces, check_toolpath, left_out_note, strays, Finding, Level};
pub use clearing::{clearing_ops, empty_flat_clearing};
pub use groups::{ToolpathGroups, ToolpathGroupsMut};
pub use no_go::{crossing, cuts_inside, detour, way_round};
pub use optimized::optimized;
pub use route::route;

/// The colours new toolpaths take in turn in the 2D view, each as red, green, blue from 0 to 255.
const TOOLPATH_COLOURS: [[u8; 3]; 6] = [[226, 92, 72], [72, 134, 226], [86, 176, 96], [226, 176, 62], [160, 96, 206], [62, 184, 190]];

/// The project's toolpaths, in the order they are listed and cut.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Toolpaths(Vec<Toolpath>);

works_as_a_list!(Toolpaths of Toolpath);

impl Toolpaths {
    /// The colour the next new toolpath takes.
    pub fn next_colour(&self) -> [u8; 3] {
        TOOLPATH_COLOURS[self.len() % TOOLPATH_COLOURS.len()]
    }

    /// Those of these toolpaths that would go through this job's material, and how deep.
    pub fn too_deep(&self, queue: &[usize], job: &Job) -> Vec<(String, f64)> {
        let (allowed, thickness) = (job.deepest_allowed(), job.thickness());
        queue
            .iter()
            .filter_map(|i| self.get(*i))
            // What its settings say, or what its moves really do where the depth comes from the shape.
            .map(|t| (t.op.name.clone(), toolpath::deepest_cut_in(&t.op, thickness).max(toolpath::deepest_move(t.moves()))))
            .filter(|(_, d)| *d > allowed + burin_geometry::geom::SAME)
            .collect()
    }

    /// The toolpaths' settings with their sums worked out with `context`, and whether that changed
    /// any: all of them, or the sum that breaks.
    pub fn ops_with(&self, context: &formula::Context) -> Result<Vec<(Op, bool)>, String> {
        let mut ops = Vec::new();
        for t in self {
            let mut op = t.op.clone();
            let moved = t.op.formulas.apply(&mut op, context).map_err(|e| tf!("{}: {}", t.op.name, e.text()))?;
            ops.push((op, moved));
        }
        Ok(ops)
    }

    /// Gives the toolpaths these settings (`ops_with`). The names of those that need working out
    /// again: the ones that changed, use a variable that did, or cut a shape that was redrawn.
    pub fn take_ops(&mut self, ops: Vec<(Op, bool)>, changed: &[String], reshaped: &[u64]) -> Vec<String> {
        let mut behind = Vec::new();
        for (t, (op, moved)) in self.iter_mut().zip(ops) {
            let uses = changed.iter().any(|name| t.op.formulas.uses(name));
            t.op = op;
            // A toolpath on a redrawn shape needs working out again too.
            let on_reshaped = t.op.source.iter().any(|id| reshaped.contains(id));
            if moved || uses || on_reshaped {
                behind.push(t.op.name.clone());
            }
        }
        behind
    }
}
