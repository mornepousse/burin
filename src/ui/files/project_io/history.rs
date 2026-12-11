//! Undo and redo: a checkpoint before each change, and what follows going back or forward.

use crate::project::Job;
use crate::ui::app::*;
use std::sync::Arc;

impl App {
    pub(crate) fn checkpoint(&mut self) {
        self.work.undo.keep(&mut self.work.doc);
        self.work.redo.clear();
        self.work.dirty = true;
    }

    pub(crate) fn do_undo(&mut self) {
        let was = self.work.doc.job.clone();
        if self.work.undo.back(&mut self.work.doc, &mut self.work.redo) {
            self.after_history();
            self.after_job_history(&was);
            self.work.notices.status = crate::i18n::tr("Undid the last change").into();
        }
    }

    pub(crate) fn do_redo(&mut self) {
        let was = self.work.doc.job.clone();
        if self.work.redo.back(&mut self.work.doc, &mut self.work.undo) {
            self.after_history();
            self.after_job_history(&was);
            self.work.notices.status = crate::i18n::tr("Redid the change").into();
        }
    }

    /// Undo or redo may have changed the sheet itself: fit the view to it again.
    fn after_job_history(&mut self, was: &Job) {
        let j = &self.work.doc.job;
        if (was.width, was.height, was.thickness, was.units) != (j.width, j.height, j.thickness, j.units) {
            self.drawing.view2d.auto_fit = true;
            self.drawing.view2d.rect = egui::Rect::NOTHING;
            self.model3d.carve.sim = None;
            self.bump_surface();
        }
    }

    fn after_history(&mut self) {
        self.drawing.rules.selected = None;
        self.drawing.rules.hover = None;
        self.drawing.rules.note = None;
        self.drawing.envelope = None;
        self.drawing.pictures.trace_preview = Arc::new(Vec::new());
        let ids: Vec<u64> = self.work.doc.vectors.iter().map(|v| v.id).collect();
        self.work.selection.shapes.retain(|s| ids.contains(s));
        self.files.import_notice.follow(&self.work.doc.import_sizes);
        self.work.model_dirty = true;
        self.work.selection.toolpath = self.work.selection.toolpath.filter(|i| *i < self.work.doc.toolpaths.len());
        self.work.selection.component = self.work.selection.component.filter(|i| *i < self.work.doc.components.len());
        self.work.dirty = true;
    }
}
