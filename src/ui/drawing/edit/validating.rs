//! The vector validator: repeated points, duplicated lines and crossings, and the fix for the first.

use crate::project::shapes::{issues, IssueKind};
use crate::project::Vector;
use crate::ui::app::*;

impl App {
    /// Looks for repeated points, duplicated lines and crossings.
    pub(crate) fn validate(&mut self) {
        let scope: Vec<&Vector> = if self.work.selection.shapes.is_empty() {
            self.work.doc.vectors.iter().filter(|v| self.work.doc.sight().shows(v)).collect()
        } else {
            self.work.chosen_vectors().collect()
        };
        let issues = issues(&scope, self.work.doc.job.width.max(self.work.doc.job.height) * 1e-5);
        self.work.notices.status = tn!(issues.len(), "Found {} issue.", "Found {} issues.", issues.len());
        self.drawing.issues = issues;
    }

    pub(in crate::ui::drawing) fn fix_zero_length(&mut self) {
        self.keep_rules(App::fix_zero_inner);
    }

    fn fix_zero_inner(&mut self) {
        self.work.checkpoint();
        self.work.doc.vectors.drop_repeated_points(&self.work.doc.job);
        self.drawing.issues.retain(|i| i.kind != IssueKind::ZeroLength);
    }
}
