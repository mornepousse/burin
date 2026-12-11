//! Joining the chosen open lines end to end.

use crate::geom::join_paths;
use crate::project::Prim;
use crate::ui::app::*;

impl App {
    /// How many closed and open lines the selection has, and would have after joining.
    pub(in crate::ui::drawing) fn join_counts(&self, tolerance: f64) -> ([usize; 2], [usize; 2]) {
        let paths = self.work.selected_paths();
        let before = [paths.iter().filter(|p| p.closed).count(), paths.iter().filter(|p| !p.closed).count()];
        let joined = join_paths(paths, tolerance);
        let after = [joined.iter().filter(|p| p.closed).count(), joined.iter().filter(|p| !p.closed).count()];
        (before, after)
    }

    pub(crate) fn join_with(&mut self, tolerance: f64) {
        self.drawing.rules.keep(&mut self.work, |work| join_chosen(work, tolerance));
    }
}

fn join_chosen(work: &mut Work, tolerance: f64) {
    let paths = work.selected_paths();
    if !paths.iter().any(|p| !p.closed) {
        work.notices.status = crate::i18n::tr("Select open lines to join.").into();
        return;
    }
    work.checkpoint();
    let joined = join_paths(paths, tolerance);
    let sel = std::mem::take(&mut work.selection.shapes);
    let piece = work.doc.vectors.shared_piece(&sel);
    work.doc.vectors.retain(|v| !sel.contains(&v.id));
    for p in joined {
        let id = work.doc.add_vector(vec![p], Prim::Free);
        work.doc.vectors.put_in_piece(&[id], piece);
        work.selection.shapes.push(id);
    }
}
