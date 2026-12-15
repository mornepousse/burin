//! Which of the project's toolpaths cut what.

use super::Doc;
use burin_geometry::geom::P;

impl Doc {
    /// The toolpaths that cut any of these shapes.
    pub fn toolpaths_cutting(&self, shapes: &[u64]) -> Vec<usize> {
        self.toolpaths.iter().enumerate().filter(|(_, t)| t.op.source.iter().any(|id| shapes.contains(id))).map(|(i, _)| i).collect()
    }

    /// The visible toolpaths of the side shown, in list order, in runs that share a tool: each
    /// run's places in the list.
    pub fn tool_files(&self) -> Vec<Vec<usize>> {
        let mut runs: Vec<Vec<usize>> = Vec::new();
        for (i, t) in self.toolpaths.iter().enumerate().filter(|(_, t)| t.visible && self.side().has_toolpath(t) && !t.moves().is_empty()) {
            match runs.last_mut() {
                // A run is made with its first toolpath in it.
                Some(run) if run.last().is_some_and(|&k| self.toolpaths[k].op.tool.same_cutter(&t.op.tool)) => run.push(i),
                _ => runs.push(vec![i]),
            }
        }
        runs
    }

    /// The toolpaths showing, on the side being worked on.
    pub fn visible_toolpaths(&self) -> Vec<usize> {
        (0..self.toolpaths.len()).filter(|i| self.toolpaths[*i].visible && self.side().has_toolpath(&self.toolpaths[*i])).collect()
    }

    /// The box round what the visible toolpaths cut, seen from above.
    pub fn box_of_visible_cuts(&self) -> Option<(P, P)> {
        let mut lo = [f64::MAX; 2];
        let mut hi = [f64::MIN; 2];
        for i in self.visible_toolpaths() {
            for m in self.toolpaths[i].moves().iter().filter(|m| !m.rapid) {
                lo = [lo[0].min(m.p[0]), lo[1].min(m.p[1])];
                hi = [hi[0].max(m.p[0]), hi[1].max(m.p[1])];
            }
        }
        (lo[0] <= hi[0]).then_some((lo, hi))
    }
}
