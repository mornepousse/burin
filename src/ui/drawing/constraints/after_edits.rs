//! Keeping the rules on the same edges, points and circles when an edit renumbers, splits or trims a shape.

use crate::project::constraints::follow_edit;
use crate::ui::app::*;

impl App {
    /// Runs an edit that may renumber a shape's points or split it, and keeps every rule on
    /// the same edge, point or circle as before, wherever that has gone.
    pub(in crate::ui::drawing) fn keep_rules<R>(&mut self, edit: impl FnOnce(&mut App) -> R) -> R {
        if self.work.doc.constraints.is_empty() {
            return edit(self);
        }
        let before = self.work.doc.vectors.clone();
        let result = edit(self);
        if let Some(dropped) = follow_edit(&mut self.work.doc, &before) {
            self.drawing.rules.failed_print = None;
            if dropped > 0 {
                self.work.notices.status = tn!(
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
    pub(in crate::ui::drawing) fn attach_trim_ends(&mut self) {
        crate::project::constraints::attach_trim_ends(&mut self.work.doc, std::mem::take(&mut self.drawing.trim_ends));
        self.drawing.rules.failed_print = None;
    }
}
