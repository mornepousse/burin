//! The sheet shown: showing another, adding, copying and removing one.

use super::canvas::View2dState;
use crate::ui::app::*;

impl View2dState {
    /// Shows another sheet; what was chosen on the one before is let go.
    pub(in crate::ui) fn show_sheet(&mut self, work: &mut Work, model3d: &mut Model3d, sheet: usize) {
        let sheet = sheet.min(work.doc.sheets().count() - 1) as u8;
        if sheet != work.doc.active_sheet {
            // The view stays put: the sheet shown is where it was drawn greyed.
            let shift = work.doc.sheets().shift(sheet as usize);
            self.camera.shift_right(shift);
            work.doc.sheets_mut().activate(sheet as usize);
            work.selection.shapes.clear();
            work.selection.component = None;
            work.selection.toolpath = work.doc.toolpaths.iter().position(|t| work.doc.side().has_toolpath(t));
            model3d.view.reset_preview();
            // The 3D view shows this sheet's board and cuts.
            work.model_dirty = true;
            model3d.view.carve.sim = None;
            model3d.view.bump_surface();
        }
    }

    /// Adds a sheet of the job's size after the others and shows it, naming it
    /// "Sheet %d".
    pub(in crate::ui) fn add_sheet(&mut self, work: &mut Work, model3d: &mut Model3d) {
        if work.doc.sheets().count() >= u8::MAX as usize {
            return;
        }
        work.checkpoint();
        // The new sheet starts with the material and origin of the one showing.
        work.doc.sheets_mut().keep_active();
        let job = work.doc.job.clone();
        work.doc.sheets_mut().add(job);
        self.show_sheet(work, model3d, work.doc.sheets().count() - 1);
        // A view that follows the sheets takes in the new one too.
        if self.camera.auto_fit {
            self.camera.rect = egui::Rect::NOTHING;
        }
        work.dirty = true;
    }

    /// Removes the sheet showing, with its shapes and toolpaths; the sheets after it move up one.
    pub(in crate::ui) fn delete_sheet(&mut self, work: &mut Work, model3d: &mut Model3d) {
        if work.doc.sheets().count() < 2 {
            return;
        }
        work.checkpoint();
        work.doc.remove_active_sheet();
        work.selection.shapes.clear();
        model3d.view.reset_preview();
        if self.camera.auto_fit {
            self.camera.rect = egui::Rect::NOTHING;
        }
        work.dirty = true;
    }

    /// A copy of sheet `k` after the last one: its material and origin, its shapes and its
    /// toolpaths (which work on the copied shapes). The copy is shown.
    pub(in crate::ui) fn duplicate_sheet(&mut self, work: &mut Work, model3d: &mut Model3d, k: usize) {
        if k >= work.doc.sheets().count() || work.doc.sheets().count() >= u8::MAX as usize {
            return;
        }
        work.checkpoint();
        let new = work.doc.duplicate_sheet(k);
        self.show_sheet(work, model3d, new);
        if self.camera.auto_fit {
            self.camera.rect = egui::Rect::NOTHING;
        }
        work.dirty = true;
    }

    /// Shows the sheet that was filled, what's on it staying chosen.
    pub(in crate::ui) fn show_nested(&mut self, work: &mut Work, model3d: &mut Model3d, sheet: usize) {
        if sheet != work.doc.active_sheet as usize {
            let chosen = std::mem::take(&mut work.selection.shapes);
            self.show_sheet(work, model3d, sheet);
            let here: Vec<u64> = work.doc.vectors.iter().filter(|v| v.sheet as usize == sheet).map(|v| v.id()).collect();
            work.selection.shapes = chosen.into_iter().filter(|id| here.contains(id)).collect();
        }
        work.dirty = true;
    }
}
