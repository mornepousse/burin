//! Dragging a point, a line or a circle while the rules are being set: it goes as far as they allow.

use crate::geom::P;
use crate::project::constraints::square_rectangles;
use crate::project::Elem;
use crate::ui::app::*;
use crate::ui::drawing::canvas::View2dState;
use crate::ui::drawing::types::Drag;

impl View2dState {
    /// Starts dragging something on the sheet while the rules are being set.
    pub(in crate::ui::drawing) fn begin_sketch_drag(&mut self, work: &mut Work, e: Elem, at: P) {
        work.checkpoint();
        square_rectangles(&mut work.doc, &[e.vector()]);
        self.drag = Drag::Sketch { elem: e, last: at };
    }

    /// Ends a drag; one that changed nothing leaves no step of undo.
    pub(in crate::ui::drawing) fn end_sketch_drag(&mut self, work: &mut Work) {
        self.drag = Drag::None;
        let same = work.undo.last().is_some_and(|before| {
            before.vectors.len() == work.doc.vectors.len() && before.vectors.iter().zip(&work.doc.vectors).all(|(a, b)| a.paths == b.paths)
        });
        if same {
            work.undo.drop_last();
        }
    }
}
