//! Undo and redo: a checkpoint before each change, and what follows going back or forward.

use crate::project::Job;
use crate::ui::app::*;
use std::sync::Arc;

impl App {
    pub(crate) fn checkpoint(&mut self) {
        self.undo.keep(&mut self.doc);
        self.redo.clear();
        self.dirty = true;
    }

    pub(crate) fn do_undo(&mut self) {
        let was = self.doc.job.clone();
        if self.undo.back(&mut self.doc, &mut self.redo) {
            self.after_history();
            self.after_job_history(&was);
            self.status = crate::i18n::tr("Undid the last change").into();
        }
    }

    pub(crate) fn do_redo(&mut self) {
        let was = self.doc.job.clone();
        if self.redo.back(&mut self.doc, &mut self.undo) {
            self.after_history();
            self.after_job_history(&was);
            self.status = crate::i18n::tr("Redid the change").into();
        }
    }

    /// Undo or redo may have changed the sheet itself: fit the view to it again.
    fn after_job_history(&mut self, was: &Job) {
        let j = &self.doc.job;
        if (was.width, was.height, was.thickness, was.units) != (j.width, j.height, j.thickness, j.units) {
            self.view2d.auto_fit = true;
            self.view2d.rect = egui::Rect::NOTHING;
            self.carve.sim = None;
            self.bump_surface();
        }
    }

    fn after_history(&mut self) {
        self.rules.selected = None;
        self.rules.hover = None;
        self.rules.note = None;
        self.envelope = None;
        self.pictures.trace_preview = Arc::new(Vec::new());
        let ids: Vec<u64> = self.doc.vectors.iter().map(|v| v.id).collect();
        self.selected.retain(|s| ids.contains(s));
        self.import_notice.follow(&self.doc.import_sizes);
        self.model_dirty = true;
        self.selected_tp = self.selected_tp.filter(|i| *i < self.doc.toolpaths.len());
        self.selected_comp = self.selected_comp.filter(|i| *i < self.doc.components.len());
        self.dirty = true;
    }
}
