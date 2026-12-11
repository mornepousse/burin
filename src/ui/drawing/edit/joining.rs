//! Joining the chosen open lines end to end.

use crate::geom::join_paths;
use crate::ui::app::*;
use crate::ui::drawing::constraints::RulesState;

/// How many closed and open lines the selection has, and would have after joining.
pub(in crate::ui) fn join_counts(work: &Work, tolerance: f64) -> ([usize; 2], [usize; 2]) {
    let paths = work.selected_paths();
    let before = [paths.iter().filter(|p| p.closed).count(), paths.iter().filter(|p| !p.closed).count()];
    let joined = join_paths(paths, tolerance);
    let after = [joined.iter().filter(|p| p.closed).count(), joined.iter().filter(|p| !p.closed).count()];
    (before, after)
}

pub(in crate::ui) fn join_with(work: &mut Work, rules: &mut RulesState, tolerance: f64) {
    rules.keep(work, |work| join_chosen(work, tolerance));
}

fn join_chosen(work: &mut Work, tolerance: f64) {
    let paths = work.selected_paths();
    if !paths.iter().any(|p| !p.closed) {
        work.notices.status = crate::i18n::tr("Select open lines to join.").into();
        return;
    }
    work.checkpoint();
    work.selection.shapes = work.doc.put_lines_instead(&work.selection.shapes, join_paths(paths, tolerance));
}
