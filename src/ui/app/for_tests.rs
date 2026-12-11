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

    pub(in crate::ui) fn open_dimension(&mut self, i: usize) {
        self.drawing.dim.open_dimension(&self.work, i)
    }

    pub(in crate::ui) fn dim_parts(
        &self,
        c: &crate::project::constraints::Constraint,
    ) -> Option<crate::ui::drawing::constraints::dim_parts::DimParts> {
        self.drawing.view2d.dim_parts(&self.work.doc, c)
    }

    pub(in crate::ui) fn set_construction(&mut self, on: bool) {
        self.drawing.rules.set_construction(&mut self.work, on)
    }

    pub(in crate::ui) fn rule_chips(&self) -> Vec<(usize, egui::Rect)> {
        self.drawing.view2d.rule_chips(&self.work.doc)
    }

    pub(in crate::ui) fn sketch_click(&mut self, f: &XformForm, at: crate::geom::P, reach: f64) {
        self.drawing.rules.sketch_click(&mut self.work, &mut self.drawing.dim, f, at, reach)
    }

    pub(in crate::ui) fn pick_for_constraint(&mut self, kind: crate::project::constraints::Kind, at: crate::geom::P, reach: f64) {
        self.drawing.rules.pick_for_constraint(&mut self.work, &mut self.drawing.dim, kind, at, reach)
    }

    pub(in crate::ui) fn bitmap_image(&mut self, index: usize) -> Option<crate::project::pictures::Image> {
        self.drawing.pictures.bitmap_image(&mut self.work, index)
    }

    pub(in crate::ui) fn refresh_sorting(&mut self, f: &mut crate::ui::drawing::bitmap::TraceForm) {
        self.drawing.pictures.refresh_sorting(&mut self.work, f)
    }

    pub(in crate::ui) fn picture_tall(&self, i: usize) -> Option<f64> {
        self.drawing.pictures.picture_tall(&self.work.doc, i)
    }

    pub(in crate::ui) fn inspected_piece(&self) -> Option<crate::geom::Piece> {
        self.drawing.measure.inspected_piece(&self.work.doc)
    }
}

/// About cutting.
impl App {
    pub(in crate::ui) fn tool_files(&self) -> Vec<Vec<usize>> {
        self.work.doc.tool_files()
    }

    pub(in crate::ui) fn piece_toolpaths(&mut self, piece: u64, only: Option<usize>) -> Result<Vec<crate::project::Toolpath>, String> {
        self.machining.piece_toolpaths(&mut self.work, &mut self.model3d, piece, only)
    }

    pub(in crate::ui) fn piece_gcode(&mut self, piece: u64, only: Option<usize>, file_name: &str) -> Result<String, String> {
        self.machining.piece_gcode(&mut self.work, &mut self.model3d, piece, only, file_name)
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

    pub(in crate::ui) fn sheet_files(&mut self, stem: &str, problems: &mut Vec<String>) -> Vec<(String, String)> {
        self.machining.sheet_files(&mut self.work.doc, stem, problems)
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

    pub(in crate::ui) fn job_sheet_html(&self, title: &str) -> String {
        self.machining.job_sheet_html(&self.work.doc, title)
    }

    pub(in crate::ui) fn write_tool_files(&mut self, dir: &std::path::Path, stem: &str, ext: &str) -> (usize, Vec<String>) {
        self.machining.write_tool_files(&mut self.work.doc, dir, stem, ext)
    }

    pub(in crate::ui) fn save_gcode_dialog(&mut self) {
        self.machining.save_gcode_dialog(&mut self.work, &mut self.model3d)
    }

    pub(in crate::ui) fn load_template(&mut self, text: &str) -> Result<(), String> {
        self.machining.load_template(&mut self.work, text)
    }

    pub(in crate::ui) fn template_of(&self, only_selected: bool) -> Result<crate::ui::toolpaths::templates::TemplateFile, String> {
        crate::ui::toolpaths::templates::saving::template_of(&self.work, only_selected)
    }

    pub(in crate::ui) fn output_problem(&mut self, only: Option<usize>) -> Option<String> {
        self.machining.output_problem(&mut self.work.doc, only)
    }

    pub(in crate::ui) fn keep_for_test(&mut self, op: crate::cam::toolpath::Op, moves: Vec<crate::cam::toolpath::Move>) {
        self.machining.keep_for_test(&mut self.work, &mut self.layout, op, moves)
    }

    pub(in crate::ui) fn gcode_text(&self, only: Option<usize>) -> Option<String> {
        self.machining.gcode_text(&self.work.doc, only)
    }

    pub(in crate::ui) fn gcode_text_named(&self, only: Option<usize>, file_name: &str) -> Option<String> {
        self.machining.gcode_text_named(&self.work.doc, only, file_name)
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
