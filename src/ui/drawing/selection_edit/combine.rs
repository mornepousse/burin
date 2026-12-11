//! Combining the selected shapes: weld, subtract, overlap.

use crate::geom::BoolOp;
use crate::project::shapes::combined;
use crate::project::{Prim, Vector};
use crate::ui::app::*;

impl App {
    pub(in crate::ui::drawing) fn can_combine(&self, op: BoolOp) -> bool {
        can_combine(&self.work, op)
    }

    pub(crate) fn boolean_selected(&mut self, op: BoolOp) {
        self.drawing.rules.keep(&mut self.work, |work| combine(work, op));
    }
}

fn combine(work: &mut Work, op: BoolOp) {
    let items: Vec<Vector> = work.chosen_vectors().cloned().collect();
    if !can_combine(work, op) || items.iter().any(|v| v.paths.iter().all(|p| !p.closed)) {
        work.notices.status = crate::i18n::tr("Select two or more closed shapes.").into();
        return;
    }
    let result = combined(&items, op);
    if result.is_empty() {
        work.notices.status = crate::i18n::tr("Those shapes don't overlap, so nothing is left.").into();
        return;
    }
    work.checkpoint();
    let sel = std::mem::take(&mut work.selection.shapes);
    let piece = work.doc.vectors.shared_piece(&sel);
    work.doc.vectors.retain(|v| !sel.contains(&v.id));
    work.selection.shapes = vec![work.doc.add_vector(result, Prim::Free)];
    work.doc.vectors.put_in_piece(&work.selection.shapes.clone(), piece);
}

/// Whether the selection can be welded, subtracted or kept where it overlaps: two shapes, or
/// to weld, one text or group whose own letters or shapes become one.
fn can_combine(work: &Work, op: BoolOp) -> bool {
    match work.selection.shapes.as_slice() {
        [] => false,
        [one] => op == BoolOp::Weld && work.doc.vectors.iter().any(|v| v.id == *one && (v.is_group() || v.prim.is_text())),
        _ => true,
    }
}
