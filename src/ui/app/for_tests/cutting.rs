//! What tests about cutting, sheets and machine files call.

use crate::cam::toolpath::Move;
use crate::cam::toolpath::Op;
use crate::project::Doc;
use crate::project::Toolpath;
use crate::ui::app::*;
use crate::ui::sheets;
use crate::ui::sheets_output;
use crate::ui::toolpaths::opdialogs;
use crate::ui::toolpaths::templates::saving;
use crate::ui::toolpaths::templates::TemplateFile;
use crate::ui::toolpaths::tpgroups;
use crate::ui::toolpaths::tpgroups::optimized;
use crate::ui::toolpaths::tpgroups::TpDrop;
use egui::Pos2;
use egui::Rect;
use std::path::{Path, PathBuf};

impl App {
    pub(in crate::ui) fn use_machine(&mut self, i: usize) {
        self.machining.machine_files.use_machine(&mut self.work.notices, i);
    }

    pub(in crate::ui) fn queued(&self, i: usize) -> Option<&Toolpath> {
        self.model3d.view.carve.anim.queued(&self.work.doc, i)
    }

    pub(in crate::ui) fn sheet_at(&self, p: Pos2) -> Option<usize> {
        self.drawing.view2d.camera.sheet_at(&self.work.doc, &self.layout, p)
    }

    pub(in crate::ui) fn show_sheet(&mut self, sheet: usize) {
        self.drawing.view2d.show_sheet(&mut self.work, &mut self.model3d, sheet)
    }

    pub(in crate::ui) fn add_sheet(&mut self) {
        self.drawing.view2d.add_sheet(&mut self.work, &mut self.model3d)
    }

    pub(in crate::ui) fn delete_sheet(&mut self) {
        self.drawing.view2d.delete_sheet(&mut self.work, &mut self.model3d)
    }

    pub(in crate::ui) fn move_selected_to_sheet(&mut self, sheet: usize) {
        sheets_output::move_selected_to_sheet(&mut self.work, sheet)
    }

    pub(in crate::ui) fn toolpath_seconds(&self, t: &Toolpath, rapid: f64) -> f64 {
        self.machining.machine_files.toolpath_seconds(&self.work.doc, t, rapid)
    }

    pub(in crate::ui) fn import_toolpath(&mut self, name: &str, text: &str) -> Result<(), String> {
        self.machining.import_toolpath(&mut self.work, &mut self.layout, name, text)
    }

    pub(in crate::ui) fn open_inlay(&mut self) {
        self.machining.tp_tools.open_inlay(&self.work.doc)
    }

    pub(in crate::ui) fn open_merge_form(&mut self) {
        self.machining.tp_tools.open_merge_form(&self.work.doc)
    }

    pub(in crate::ui) fn warn_if_too_deep(&mut self, queue: &[usize]) {
        opdialogs::warn_if_too_deep(&mut self.work, queue)
    }

    pub(in crate::ui) fn report_loaded_posts(&mut self, files: Vec<PathBuf>) {
        self.machining.machine_files.report_loaded_posts(&mut self.work.notices, files)
    }

    pub(in crate::ui) fn open_tool_list(&mut self, target: Option<u8>) {
        self.machining.tool_list.open_tool_list(&self.work.doc, target)
    }

    pub(in crate::ui) fn open_array_form(&mut self) {
        self.machining.tp_tools.open_array_form(&self.work.doc)
    }

    pub(in crate::ui) fn edit_toolpath(&mut self) {
        self.machining.edit_toolpath(&mut self.work)
    }

    pub(in crate::ui) fn keep_calculated(&mut self, results: Vec<(Op, std::sync::Arc<Vec<Move>>)>, editing: Option<usize>) {
        let made = self.machining.keep_calculated(&mut self.work, results, editing);
        self.show_worked_out(made)
    }

    pub(in crate::ui) fn material_accepted(&mut self, before: &Doc) {
        self.machining.stale.material_accepted(&mut self.work, before)
    }

    pub(in crate::ui) fn group_visible_toolpaths(&mut self) {
        tpgroups::group_visible_toolpaths(&mut self.work)
    }

    pub(in crate::ui) fn set_group_optimized(&mut self, name: &str, on: bool) {
        optimized::set_group_optimized(&mut self.work, name, on)
    }

    pub(in crate::ui) fn optimized_for_output(&self, chosen: &[&Toolpath]) -> Option<Vec<Toolpath>> {
        self.machining.machine_files.optimized_for_output(&self.work.doc, chosen)
    }

    pub(in crate::ui) fn tool_files(&self) -> Vec<Vec<usize>> {
        self.work.doc.tool_files()
    }

    pub(in crate::ui) fn piece_toolpaths(&mut self, piece: u64, only: Option<usize>) -> Result<Vec<Toolpath>, String> {
        self.machining.machine_files.piece_toolpaths(&mut self.work, &mut self.model3d, piece, only)
    }

    pub(in crate::ui) fn piece_gcode(&mut self, piece: u64, only: Option<usize>, file_name: &str) -> Result<String, String> {
        self.machining.machine_files.piece_gcode(&mut self.work, &mut self.model3d, piece, only, file_name)
    }

    pub(in crate::ui) fn sheet_rect(&self, k: usize) -> Rect {
        self.drawing.view2d.camera.sheet_rect(&self.work.doc, k)
    }

    pub(in crate::ui) fn rename_sheet(&mut self, k: usize, name: &str) {
        sheets::rename_sheet(&mut self.work, k, name)
    }

    pub(in crate::ui) fn duplicate_sheet(&mut self, k: usize) {
        self.drawing.view2d.duplicate_sheet(&mut self.work, &mut self.model3d, k)
    }

    pub(in crate::ui) fn sheet_files(&mut self, stem: &str, problems: &mut Vec<String>) -> Vec<(String, String)> {
        self.machining.sheet_files(&mut self.work.doc, stem, problems)
    }

    pub(in crate::ui) fn move_toolpath_to_sheet(&mut self, i: usize, sheet: usize) {
        sheets_output::move_toolpath_to_sheet(&mut self.work, i, sheet)
    }

    pub(in crate::ui) fn move_toolpath_to_other_face(&mut self, i: usize) {
        sheets_output::move_toolpath_to_other_face(&mut self.work, i)
    }

    pub(in crate::ui) fn gcode_from(&self, chosen: &[&Toolpath], file_name: &str) -> Option<String> {
        self.machining.machine_files.gcode_from(&self.work.doc, chosen, file_name)
    }

    pub(in crate::ui) fn job_sheet_html(&self, title: &str) -> String {
        self.machining.machine_files.job_sheet_html(&self.work.doc, title)
    }

    pub(in crate::ui) fn write_tool_files(&mut self, dir: &Path, stem: &str, ext: &str) -> (usize, Vec<String>) {
        self.machining.machine_files.write_tool_files(&mut self.work.doc, dir, stem, ext)
    }

    pub(in crate::ui) fn save_gcode_dialog(&mut self) {
        self.machining.save_gcode_dialog(&mut self.work, &mut self.model3d)
    }

    pub(in crate::ui) fn load_template(&mut self, text: &str) -> Result<(), String> {
        self.machining.load_template(&mut self.work, text)
    }

    pub(in crate::ui) fn template_of(&self, only_selected: bool) -> Result<TemplateFile, String> {
        saving::template_of(&self.work, only_selected)
    }

    pub(in crate::ui) fn output_problem(&mut self, only: Option<usize>) -> Option<String> {
        self.machining.output_problem(&mut self.work.doc, only)
    }

    pub(in crate::ui) fn keep_for_test(&mut self, op: Op, moves: Vec<Move>) {
        let made = self.machining.keep_for_test(&mut self.work, op, moves);
        self.show_worked_out(made)
    }

    pub(in crate::ui) fn gcode_text(&self, only: Option<usize>) -> Option<String> {
        self.machining.machine_files.gcode_text(&self.work.doc, only)
    }

    pub(in crate::ui) fn gcode_text_named(&self, only: Option<usize>, file_name: &str) -> Option<String> {
        self.machining.machine_files.gcode_text_named(&self.work.doc, only, file_name)
    }

    pub(in crate::ui) fn drop_toolpath(&mut self, src: usize, drop: TpDrop) {
        tpgroups::drop_toolpath(&mut self.work, &mut self.model3d, src, drop)
    }

    pub(in crate::ui) fn put_in_group(&mut self, i: usize, name: Option<String>) {
        tpgroups::put_in_group(&mut self.work, i, name)
    }

    pub(in crate::ui) fn take_out_of_group(&mut self, i: usize) {
        tpgroups::take_out_of_group(&mut self.work, i)
    }

    pub(in crate::ui) fn ungroup_toolpaths(&mut self, name: &str) {
        tpgroups::ungroup_toolpaths(&mut self.work, name)
    }

    pub(in crate::ui) fn rename_toolpath_group(&mut self, old: &str, new: &str) {
        self.machining.tp_list.rename_toolpath_group(&mut self.work, old, new)
    }

    pub(in crate::ui) fn delete_toolpath_group(&mut self, name: &str) {
        tpgroups::delete_toolpath_group(&mut self.work, &mut self.model3d, name)
    }

    pub(in crate::ui) fn recalculate_all(&mut self) {
        self.machining.recalculate_all(&mut self.work, &mut self.model3d)
    }

    pub(in crate::ui) fn poll_recalc(&mut self) {
        let made = self.machining.poll_recalc(&mut self.work, &mut self.model3d);
        self.show_worked_out(made)
    }

    pub(in crate::ui) fn calculate_from_form(&mut self) {
        let made = self.machining.calculate_from_form(&mut self.work, &mut self.model3d);
        self.show_worked_out(made)
    }

    pub(in crate::ui) fn confirm_depth_then_calculate(&mut self) {
        let made = self.machining.confirm_depth_then_calculate(&mut self.work, &mut self.model3d);
        self.show_worked_out(made)
    }

    pub(in crate::ui) fn start_op(&mut self, kind: crate::cam::toolpath::OpKind) {
        self.machining.start_op(&mut self.work, &mut self.drawing.pictures, kind)
    }
}
