//! Trimming: the stretch of a line between its crossings with other lines is taken away.

use crate::geom::P;
use crate::ui::app::*;

impl App {
    /// Removes the stretch of line under `at` between its crossings with other lines.
    pub(crate) fn trim_at(&mut self, at: P, reach: f64, delete_whole: bool) -> bool {
        let done = self.keep_rules(|a| a.trim_inner(at, reach, delete_whole));
        self.attach_trim_ends();
        done
    }

    fn trim_inner(&mut self, at: P, reach: f64, delete_whole: bool) -> bool {
        let Some(t) = self.doc.trim_target(at, reach) else { return false };
        if !delete_whole && !t.is_crossed() {
            self.status = crate::i18n::tr("That line doesn't cross anything. Hold Shift and click to delete it.").into();
            return false;
        }
        self.checkpoint();
        if delete_whole {
            t.delete(&mut self.doc);
        } else {
            self.trim_ends = t.trim(&mut self.doc);
        }
        self.selected.retain(|s| self.doc.vectors.iter().any(|v| v.id == *s));
        true
    }
}
