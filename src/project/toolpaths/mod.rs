//! The project's toolpaths together: groups of them, the order they are cut in, which are behind
//! their shapes, and what there is to say before they are cut.

use super::Doc;
use crate::cam::toolpath;

mod checks;
mod clearing;
mod following;
mod groups;
mod making;
mod merging;
mod optimized;
mod route;

pub use checks::{check_codes, check_toolpath, strays, Finding, Level};
pub use clearing::clearing_ops;
pub use optimized::optimized;
pub use route::route;

/// The colours new toolpaths take in turn in the 2D view, each as red, green, blue from 0 to 255.
const TOOLPATH_COLOURS: [[u8; 3]; 6] = [[226, 92, 72], [72, 134, 226], [86, 176, 96], [226, 176, 62], [160, 96, 206], [62, 184, 190]];

impl Doc {
    /// The colour the next new toolpath takes.
    pub fn next_toolpath_colour(&self) -> [u8; 3] {
        TOOLPATH_COLOURS[self.toolpaths.len() % TOOLPATH_COLOURS.len()]
    }

    /// The toolpaths that would go through the material as it is now.
    pub fn too_deep_toolpaths(&self, queue: &[usize]) -> Vec<(String, f64)> {
        let (allowed, thickness) = (self.job.deepest_allowed(), self.job.thickness);
        queue
            .iter()
            .filter_map(|i| self.toolpaths.get(*i))
            // What its settings say, or what its moves really do where the depth comes from the shape.
            .map(|t| (t.op.name.clone(), toolpath::deepest_cut_in(&t.op, thickness).max(toolpath::deepest_move(&t.moves))))
            .filter(|(_, d)| *d > allowed + crate::geometry::geom::SAME)
            .collect()
    }
}
