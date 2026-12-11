//! The vector validator: repeated points, duplicated lines and crossings, and the fix for the first.

use crate::project::shapes::{issues, IssueKind};
use crate::project::Vector;
use crate::ui::app::*;

impl DrawingBoard {
    /// Looks for repeated points, duplicated lines and crossings.
    pub(in crate::ui) fn validate(&mut self, work: &mut Work) {
        let scope: Vec<&Vector> = if work.selection.shapes.is_empty() {
            work.doc.vectors.iter().filter(|v| work.doc.sight().shows(v)).collect()
        } else {
            work.chosen_vectors().collect()
        };
        let issues = issues(&scope, work.doc.job.width.max(work.doc.job.height) * 1e-5);
        work.notices.status = tn!(issues.len(), "Found {} issue.", "Found {} issues.", issues.len());
        self.issues = issues;
    }

    pub(in crate::ui) fn fix_zero_length(&mut self, work: &mut Work) {
        self.rules.keep(work, drop_repeated_points);
        self.issues.retain(|i| i.kind != IssueKind::ZeroLength);
    }
}

fn drop_repeated_points(work: &mut Work) {
    work.checkpoint();
    work.doc.vectors.drop_repeated_points(&work.doc.job);
}
