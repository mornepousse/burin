//! Dragging a point, a line or a circle while the rules are being set: it goes as far as they allow.

use super::solver::{collapses, solve, square_rectangles, Pins};
use crate::geom::as_circle;
use crate::geom::{self, Path, P};
use crate::ui::app::*;
use crate::ui::drawing::types::{Drag, Elem};

impl App {
    /// Starts dragging something on the sheet while the rules are being set.
    pub(in crate::ui::drawing) fn begin_sketch_drag(&mut self, e: Elem, at: P) {
        self.checkpoint();
        square_rectangles(&mut self.doc, &[e.vector()]);
        self.view2d.drag = Drag::Sketch { elem: e, last: at };
    }

    /// Moves what is being dragged, as far as the rules let it go.
    pub(in crate::ui::drawing) fn sketch_drag(&mut self, e: Elem, from: P, to: P) {
        let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
        let mut trial = self.doc.clone();
        let Some(v) = trial.vectors.iter_mut().find(|v| v.id == e.vector()) else { return };
        let mut pins = Pins::default();
        match e {
            Elem::Node { v: id, path, node } => {
                let Some(p) = v.paths.get_mut(path).and_then(|p| p.pts.get_mut(node)) else { return };
                *p = to;
                v.prim = Prim::Free;
                pins.node = Some((id, path, node));
            }
            Elem::Seg { v: id, path, seg } => {
                let Some(p) = v.paths.get_mut(path) else { return };
                let n = p.pts.len();
                if n < 2 {
                    return;
                }
                let next = (seg + 1) % n;
                for i in [seg, next] {
                    p.pts[i] = [p.pts[i][0] + dx, p.pts[i][1] + dy];
                    pins.also.push((id, path, i));
                }
                v.prim = Prim::Free;
            }
            Elem::Centre { v: id } => {
                for q in v.paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
                    *q = [q[0] + dx, q[1] + dy];
                }
                v.prim.translate(dx, dy);
                pins.vectors.push(id);
            }
            Elem::Round { v: id } => {
                // Dragging the edge of a circle changes its size.
                let [only] = v.paths.as_slice() else { return };
                let Some((c, _)) = as_circle(only) else { return };
                let r = (to[0] - c[0]).hypot(to[1] - c[1]).max(geom::NEAR);
                v.paths = vec![Path::closed(geom::circle(c, r))];
                v.prim = Prim::Circle { c, r };
                pins.vectors.push(id);
            }
        }
        // First with the dragged part exactly under the pointer; failing that, the rules place it
        // as close as they allow. If nothing works it stays where it was.
        let mut exact = trial.clone();
        if solve(&mut exact, &pins) && !collapses(&self.doc, &exact) {
            self.doc = exact;
        } else if solve(&mut trial, &Pins::default()) && !collapses(&self.doc, &trial) {
            self.doc = trial;
        }
    }

    /// Ends a drag; one that changed nothing leaves no step of undo.
    pub(in crate::ui::drawing) fn end_sketch_drag(&mut self) {
        self.view2d.drag = Drag::None;
        let same = self.undo.last().is_some_and(|before| {
            before.vectors.len() == self.doc.vectors.len() && before.vectors.iter().zip(&self.doc.vectors).all(|(a, b)| a.paths == b.paths)
        });
        if same {
            self.undo.drop_last();
        }
    }
}
