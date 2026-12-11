//! The vector validator: repeated points, duplicated lines and crossings, and the fix for the first.

use crate::project::shapes::{issues, IssueKind};
use crate::project::Vector;
use crate::ui::app::*;

impl App {
    /// Looks for repeated points, duplicated lines and crossings.
    pub(crate) fn validate(&mut self) {
        let scope: Vec<&Vector> = if self.selected.is_empty() {
            self.doc.vectors.iter().filter(|v| self.doc.sight().shows(v)).collect()
        } else {
            self.chosen_vectors().collect()
        };
        let issues = issues(&scope, self.doc.job.width.max(self.doc.job.height) * 1e-5);
        self.status = tn!(issues.len(), "Found {} issue.", "Found {} issues.", issues.len());
        self.issues = issues;
    }

    pub(in crate::ui::drawing) fn fix_zero_length(&mut self) {
        self.keep_rules(App::fix_zero_inner);
    }

    fn fix_zero_inner(&mut self) {
        self.checkpoint();
        self.doc.vectors.drop_repeated_points(&self.doc.job);
        self.issues.retain(|i| i.kind != IssueKind::ZeroLength);
    }
}
