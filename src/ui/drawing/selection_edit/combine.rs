//! Combining the selected shapes: weld, subtract, overlap.

use crate::geom::BoolOp;
use crate::project::shapes::combined;
use crate::project::{Prim, Vector};
use crate::ui::app::*;

impl App {
    /// Whether the selection can be welded, subtracted or kept where it overlaps: two shapes, or
    /// to weld, one text or group whose own letters or shapes become one.
    pub(in crate::ui::drawing) fn can_combine(&self, op: BoolOp) -> bool {
        match self.work.selection.shapes.as_slice() {
            [] => false,
            [one] => op == BoolOp::Weld && self.work.doc.vectors.iter().any(|v| v.id == *one && (v.is_group() || v.prim.is_text())),
            _ => true,
        }
    }

    pub(crate) fn boolean_selected(&mut self, op: BoolOp) {
        self.keep_rules(|a| a.boolean_inner(op));
    }

    fn boolean_inner(&mut self, op: BoolOp) {
        let items: Vec<Vector> = self.work.chosen_vectors().cloned().collect();
        if !self.can_combine(op) || items.iter().any(|v| v.paths.iter().all(|p| !p.closed)) {
            self.work.notices.status = crate::i18n::tr("Select two or more closed shapes.").into();
            return;
        }
        let result = combined(&items, op);
        if result.is_empty() {
            self.work.notices.status = crate::i18n::tr("Those shapes don't overlap, so nothing is left.").into();
            return;
        }
        self.work.checkpoint();
        let sel = std::mem::take(&mut self.work.selection.shapes);
        let piece = self.work.doc.vectors.shared_piece(&sel);
        self.work.doc.vectors.retain(|v| !sel.contains(&v.id));
        self.work.selection.shapes = vec![self.work.doc.add_vector(result, Prim::Free)];
        self.work.doc.vectors.put_in_piece(&self.work.selection.shapes.clone(), piece);
    }
}
