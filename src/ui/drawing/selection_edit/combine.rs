//! Combining the selected shapes: weld, subtract, overlap.

use crate::geom::{self, BoolOp};
use crate::ui::app::*;

impl App {
    /// Whether the selection can be welded, subtracted or kept where it overlaps: two shapes, or
    /// to weld, one text or group whose own letters or shapes become one.
    pub(in crate::ui::drawing) fn can_combine(&self, op: BoolOp) -> bool {
        match self.selected.as_slice() {
            [] => false,
            [one] => {
                op == BoolOp::Weld && self.doc.vectors.iter().any(|v| v.id == *one && (v.is_group() || matches!(v.prim, Prim::Text { .. })))
            }
            _ => true,
        }
    }

    pub(crate) fn boolean_selected(&mut self, op: BoolOp) {
        self.keep_rules(|a| a.boolean_inner(op));
    }

    fn boolean_inner(&mut self, op: BoolOp) {
        let items: Vec<Vector> = self.chosen_vectors().cloned().collect();
        if !self.can_combine(op) || items.iter().any(|v| v.paths.iter().all(|p| !p.closed)) {
            self.status = crate::i18n::tr("Select two or more closed shapes.").into();
            return;
        }
        let mut result = items[0].solid_outline();
        for v in &items[1..] {
            result = geom::boolean(&result, &v.solid_outline(), op);
        }
        if result.is_empty() {
            self.status = crate::i18n::tr("Those shapes don't overlap, so nothing is left.").into();
            return;
        }
        self.checkpoint();
        let sel = std::mem::take(&mut self.selected);
        let piece = self.doc.shared_piece(&sel);
        self.doc.vectors.retain(|v| !sel.contains(&v.id));
        self.selected = vec![self.doc.add_vector(result, Prim::Free)];
        self.doc.put_in_piece(&self.selected.clone(), piece);
    }
}
