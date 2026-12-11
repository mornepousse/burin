//! Dragging a point, a line or a circle while the rules are being set: it goes as far as they allow.

use crate::geom::P;
use crate::project::constraints::square_rectangles;
use crate::project::Elem;
use crate::ui::app::*;
use crate::ui::drawing::types::Drag;

impl App {
    /// Starts dragging something on the sheet while the rules are being set.
    pub(in crate::ui::drawing) fn begin_sketch_drag(&mut self, e: Elem, at: P) {
        self.work.checkpoint();
        square_rectangles(&mut self.work.doc, &[e.vector()]);
        self.drawing.view2d.drag = Drag::Sketch { elem: e, last: at };
    }

    /// Ends a drag; one that changed nothing leaves no step of undo.
    pub(in crate::ui::drawing) fn end_sketch_drag(&mut self) {
        self.drawing.view2d.drag = Drag::None;
        let same = self.work.undo.last().is_some_and(|before| {
            before.vectors.len() == self.work.doc.vectors.len()
                && before.vectors.iter().zip(&self.work.doc.vectors).all(|(a, b)| a.paths == b.paths)
        });
        if same {
            self.work.undo.drop_last();
        }
    }
}
