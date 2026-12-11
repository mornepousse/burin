//! The toolpaths and the shapes they cut: which they follow, and which toolpaths are behind theirs.

use crate::cam::toolpath::{self, Op, OpKind, VectorFilter};
use crate::geometry::geom::Path;
use crate::project::Doc;

impl Doc {
    /// The shapes of the chosen ones a path should use, in the order that matters to it.
    pub fn op_paths(&self, op: &Op, chosen: &[u64]) -> Vec<Path> {
        let cut_ids: Vec<u64> = self.cut_ids(chosen);
        let by_click = || -> Vec<Path> {
            cut_ids.iter().filter_map(|id| self.vectors.iter().find(|v| v.id == *id)).flat_map(|v| v.paths.iter().cloned()).collect()
        };
        let by_drawing =
            || -> Vec<Path> { self.vectors.iter().filter(|v| cut_ids.contains(&v.id)).flat_map(|v| v.paths.iter().cloned()).collect() };
        match op.kind {
            OpKind::Rough3D | OpKind::Finish3D => match op.boundary {
                toolpath::Boundary::Model => {
                    self.components.iter().filter(|c| self.is_in_model(c)).flat_map(|c| c.paths.iter().cloned()).collect()
                }
                toolpath::Boundary::Selected => by_click(),
                toolpath::Boundary::Material => Vec::new(),
            },
            _ if op.kind == OpKind::Moulding || op.order == toolpath::Order::AsDrawn => by_click(),
            _ => by_drawing(),
        }
    }

    /// The chosen shapes that can be cut: construction geometry is left out.
    pub fn cut_ids(&self, chosen: &[u64]) -> Vec<u64> {
        chosen.iter().copied().filter(|id| self.vectors.iter().any(|v| v.id == *id && !v.construction)).collect()
    }

    /// Shapes that pass a set of filters, in drawing order.
    pub fn filter_ids(&self, f: &VectorFilter, tool_dia: f64) -> Vec<u64> {
        self.vectors
            .iter()
            .filter(|v| !v.construction)
            .filter(|v| {
                let layer_ok = if f.visible_layers { self.shows(v) } else { f.layers.contains(&v.layer) };
                if !layer_ok {
                    return false;
                }
                let closed = v.paths.iter().all(|p| p.closed);
                if !closed {
                    return f.open;
                }
                if !f.closed {
                    return false;
                }
                if !f.only_circles {
                    return true;
                }
                let [only] = v.paths.as_slice() else { return false };
                let Some((_, r)) = crate::geometry::geom::as_circle(only) else { return false };
                let d = r * 2.0;
                match f.circle_match {
                    1 => (d - tool_dia).abs() <= f.tolerance,
                    2 => (d - f.diameter).abs() <= f.tolerance,
                    _ => true,
                }
            })
            .map(|v| v.id)
            .collect()
    }

    /// The toolpaths whose shapes have changed, each with its settings and its shapes as they are now.
    pub fn follow_tasks(&mut self) -> Vec<(usize, Op)> {
        // Shapes chosen by filter are chosen afresh, in case the drawing has changed.
        let chosen: Vec<(usize, Vec<u64>)> = self
            .toolpaths
            .iter()
            .enumerate()
            .filter_map(|(i, t)| t.op.selector.as_ref().map(|f| (i, self.filter_ids(f, t.op.tool.dia))))
            .collect();
        for (i, ids) in chosen {
            self.toolpaths[i].op.source = ids;
        }
        let mut tasks = Vec::new();
        let shapes = self.current_paths();
        for (i, tp) in self.toolpaths.iter().enumerate() {
            if tp.op.source.is_empty() || tp.op.merged || !self.same_material(tp.sheet as usize) {
                continue;
            }
            let paths: Vec<Path> = tp.op.source.iter().filter_map(|id| shapes.get(id)).flat_map(|lines| lines.iter().cloned()).collect();
            if !paths.is_empty() && paths != tp.op.paths {
                let mut op = tp.op.clone();
                // Tabs put on the shapes go where the shapes went, at the same place along them,
                // as a tab is kept as a piece of its shape and how far along it.
                op.tab_spots = crate::cam::toolpath::carry_tabs(&tp.op.paths, &paths, &tp.op.tab_spots);
                op.paths = paths;
                tasks.push((i, op));
            }
        }
        tasks
    }
}
