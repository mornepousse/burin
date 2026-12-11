//! Keeping the rules on the same edges, points and circles when an edit renumbers, splits or trims a shape.

use super::RulesState;
use crate::project::constraints::{attach_trim_ends, follow_edit, TrimEnd};
use crate::ui::app::Work;

impl RulesState {
    /// Runs an edit that may renumber a shape's points or split it, and keeps every rule on
    /// the same edge, point or circle as before, wherever that has gone.
    pub(in crate::ui::drawing) fn keep<R>(&mut self, work: &mut Work, edit: impl FnOnce(&mut Work) -> R) -> R {
        if work.doc.constraints.is_empty() {
            return edit(work);
        }
        let before = work.doc.vectors.clone();
        let result = edit(work);
        if let Some(dropped) = follow_edit(&mut work.doc, &before) {
            self.failed_print = None;
            if dropped > 0 {
                work.notices.status = tn!(
                    dropped,
                    "{dropped} rule on the part that changed was removed.",
                    "{dropped} rules on the part that changed were removed."
                );
            }
        }
        result
    }

    /// Ties the ends a trim just made to the lines that cut them, so the outline stays closed
    /// when the rules change later. A drawing with no rules on these shapes stays without any.
    pub(in crate::ui::drawing) fn attach_trim_ends(&mut self, work: &mut Work, ends: Vec<TrimEnd>) {
        attach_trim_ends(&mut work.doc, ends);
        self.failed_print = None;
    }
}
