//! What tests call on `App` itself. A test reaches `App` through its harness, one part at a time, so
//! it can't hand one part to another: each of these does it, in one line, and nothing more. The
//! program calls the parts.

use super::*;

impl App {
    pub(in crate::ui) fn use_machine(&mut self, i: usize) {
        self.machining.use_machine(&mut self.work.notices, i);
    }

    pub(in crate::ui) fn refresh_model(&mut self) {
        self.model3d.refresh_model(&mut self.work);
    }

    pub(in crate::ui) fn model_top(&mut self) -> Option<f64> {
        self.model3d.top(&mut self.work)
    }

    pub(in crate::ui) fn start_xform(&mut self, kind: Xform) {
        self.drawing.start_xform(&self.work, &mut self.layout, kind);
    }

    pub(in crate::ui) fn start_constraint_form(&mut self) {
        self.drawing.start_constraint_form(&self.work, &mut self.layout);
    }
}

/// About cutting.
impl App {
    pub(in crate::ui) fn tool_files(&self) -> Vec<Vec<usize>> {
        self.work.doc.tool_files()
    }

    pub(in crate::ui) fn sheet_rect(&self, k: usize) -> egui::Rect {
        self.drawing.view2d.sheet_rect(&self.work.doc, k)
    }

    pub(in crate::ui) fn rename_sheet(&mut self, k: usize, name: &str) {
        crate::ui::sheets::rename_sheet(&mut self.work, k, name)
    }

    pub(in crate::ui) fn duplicate_sheet(&mut self, k: usize) {
        self.drawing.duplicate_sheet(&mut self.work, &mut self.model3d, k)
    }

    pub(in crate::ui) fn move_toolpath_to_sheet(&mut self, i: usize, sheet: usize) {
        crate::ui::sheets_output::move_toolpath_to_sheet(&mut self.work, i, sheet)
    }

    pub(in crate::ui) fn move_toolpath_to_other_face(&mut self, i: usize) {
        crate::ui::sheets_output::move_toolpath_to_other_face(&mut self.work, i)
    }

    pub(in crate::ui) fn gcode_from(&self, chosen: &[&crate::project::Toolpath], file_name: &str) -> Option<String> {
        self.machining.gcode_from(&self.work.doc, chosen, file_name)
    }

    pub(in crate::ui) fn load_template(&mut self, text: &str) -> Result<(), String> {
        self.machining.load_template(&mut self.work, text)
    }

    pub(in crate::ui) fn template_of(&self, only_selected: bool) -> Result<crate::ui::toolpaths::templates::TemplateFile, String> {
        crate::ui::toolpaths::templates::saving::template_of(&self.work, only_selected)
    }

    pub(in crate::ui) fn drop_toolpath(&mut self, src: usize, drop: crate::ui::toolpaths::tpgroups::TpDrop) {
        crate::ui::toolpaths::tpgroups::drop_toolpath(&mut self.work, &mut self.model3d, src, drop)
    }

    pub(in crate::ui) fn put_in_group(&mut self, i: usize, name: Option<String>) {
        crate::ui::toolpaths::tpgroups::put_in_group(&mut self.work, i, name)
    }

    pub(in crate::ui) fn take_out_of_group(&mut self, i: usize) {
        crate::ui::toolpaths::tpgroups::take_out_of_group(&mut self.work, i)
    }

    pub(in crate::ui) fn ungroup_toolpaths(&mut self, name: &str) {
        crate::ui::toolpaths::tpgroups::ungroup_toolpaths(&mut self.work, name)
    }

    pub(in crate::ui) fn rename_toolpath_group(&mut self, old: &str, new: &str) {
        self.machining.tp_list.rename_toolpath_group(&mut self.work, old, new)
    }

    pub(in crate::ui) fn delete_toolpath_group(&mut self, name: &str) {
        crate::ui::toolpaths::tpgroups::delete_toolpath_group(&mut self.work, &mut self.model3d, name)
    }
}
