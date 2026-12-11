//! Trimming: the stretch of a line between its crossings with other lines is taken away.

use crate::geom::P;
use crate::project::shapes::TrimTarget;
use crate::ui::app::*;

impl App {
    /// Removes the stretch of line under `at` between its crossings with other lines.
    pub(crate) fn trim_at(&mut self, at: P, reach: f64, delete_whole: bool) -> bool {
        let done = self.keep_rules(|a| a.trim_inner(at, reach, delete_whole));
        self.attach_trim_ends();
        done
    }

    fn trim_inner(&mut self, at: P, reach: f64, delete_whole: bool) -> bool {
        let Some(t) = TrimTarget::at(&self.work.doc.vectors, self.work.doc.sight(), at, reach) else { return false };
        if !delete_whole && !t.is_crossed() {
            self.work.notices.status = crate::i18n::tr("That line doesn't cross anything. Hold Shift and click to delete it.").into();
            return false;
        }
        self.work.checkpoint();
        if delete_whole {
            t.delete(&mut self.work.doc.vectors);
        } else {
            self.drawing.trim_ends = t.trim(&mut self.work.doc.vectors);
        }
        self.work.selection.shapes.retain(|s| self.work.doc.vectors.iter().any(|v| v.id == *s));
        true
    }
}
