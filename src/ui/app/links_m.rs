//! What other folders still call on `App` about cutting, each in one line: taken away once they call
//! the object itself.

use super::App;

impl App {
    pub(in crate::ui) fn moves_round_zones<'a>(
        &self,
        moves: &'a [crate::cam::toolpath::Move],
        tool_dia: f64,
    ) -> std::borrow::Cow<'a, [crate::cam::toolpath::Move]> {
        self.work.doc.moves_round_zones(moves, tool_dia)
    }

    pub(in crate::ui) fn usual_rapid(&self) -> f64 {
        self.work.doc.job.usual_rapid()
    }

    pub(in crate::ui) fn queued(&self, i: usize) -> Option<&crate::project::Toolpath> {
        self.model3d.carve.queued(&self.work.doc, i)
    }

    pub(in crate::ui) fn restore_tools(&mut self) {
        crate::ui::settings_io::restore_tools(&mut self.work.doc)
    }

    pub(in crate::ui) fn sheet_at(&self, p: egui::Pos2) -> Option<usize> {
        self.drawing.view2d.sheet_at(&self.work.doc, &self.layout, p)
    }

    pub(in crate::ui) fn paint_other_sheets(&self, painter: &egui::Painter, hovered: Option<usize>) {
        self.drawing.view2d.paint_other_sheets(&self.work.doc, &self.layout, painter, hovered)
    }

    pub(in crate::ui) fn sheet_chip_label(&self, compact: bool) -> String {
        crate::ui::sheets::sheet_chip_label(&self.work.doc, compact)
    }

    pub(in crate::ui) fn show_sheet(&mut self, sheet: usize) {
        self.drawing.show_sheet(&mut self.work, &mut self.model3d, sheet)
    }

    pub(in crate::ui) fn add_sheet(&mut self) {
        self.drawing.add_sheet(&mut self.work, &mut self.model3d)
    }

    pub(in crate::ui) fn delete_sheet(&mut self) {
        self.drawing.delete_sheet(&mut self.work, &mut self.model3d)
    }

    pub(in crate::ui) fn move_selected_to_sheet(&mut self, sheet: usize) {
        crate::ui::sheets_output::move_selected_to_sheet(&mut self.work, sheet)
    }

    pub(in crate::ui) fn toolpath_seconds(&self, t: &crate::project::Toolpath, rapid: f64) -> f64 {
        self.machining.toolpath_seconds(&self.work.doc, t, rapid)
    }

    pub(in crate::ui) fn machine_rates(&self) -> Option<(f64, f64, f64)> {
        self.machining.machines.rates(&self.work.doc)
    }

    pub(in crate::ui) fn checks_window(&mut self, ctx: &egui::Context) {
        self.machining.checks_window(&mut self.work, &mut self.model3d, ctx)
    }

    pub(in crate::ui) fn resume_window(&mut self, ctx: &egui::Context) {
        self.machining.resume_window(&mut self.work, &mut self.model3d, ctx)
    }

    pub(in crate::ui) fn import_toolpath_dialog(&mut self) {
        self.machining.import_toolpath_dialog(&mut self.work, &mut self.layout)
    }

    pub(in crate::ui) fn import_toolpath(&mut self, name: &str, text: &str) -> Result<(), String> {
        self.machining.import_toolpath(&mut self.work, &mut self.layout, name, text)
    }

    pub(in crate::ui) fn open_inlay(&mut self) {
        self.machining.tp_tools.open_inlay(&self.work.doc)
    }

    pub(in crate::ui) fn save_job_sheet_dialog(&mut self, ctx: &egui::Context, open_after: bool) {
        self.machining.save_job_sheet_dialog(&mut self.work, ctx, open_after)
    }

    pub(in crate::ui) fn open_machine_setup(&mut self) {
        self.machining.machines.open_machine_setup()
    }

    pub(in crate::ui) fn machine_setup_window(&mut self, ctx: &egui::Context) {
        self.machining.machine_setup_window(&mut self.work.notices, ctx)
    }

    pub(in crate::ui) fn open_merge_form(&mut self) {
        self.machining.tp_tools.open_merge_form(&self.work.doc)
    }

    pub(in crate::ui) fn merge_window(&mut self, ctx: &egui::Context) {
        self.machining.tp_tools.merge_window(&mut self.work, &mut self.model3d, ctx)
    }

    pub(in crate::ui) fn paint_zones(&self, painter: &egui::Painter) {
        self.drawing.view2d.paint_zones(&self.work.doc, painter)
    }

    pub(in crate::ui) fn zero_card(&mut self, ui: &mut egui::Ui, anchor: crate::project::Datum, unit: &str) {
        crate::ui::toolpaths::op_forms::zero::zero_card(&mut self.work, ui, anchor, unit)
    }

    pub(in crate::ui) fn warn_if_too_deep(&mut self, queue: &[usize]) {
        crate::ui::toolpaths::opdialogs::warn_if_too_deep(&mut self.work, queue)
    }

    pub(in crate::ui) fn open_passes(&mut self, op: &crate::cam::toolpath::Op) {
        self.machining.tp_list.open_passes(op)
    }

    pub(in crate::ui) fn open_selector(&mut self, op: &crate::cam::toolpath::Op) {
        self.machining.tp_list.open_selector(&self.work.doc, op)
    }

    pub(in crate::ui) fn quality_list(&mut self, ui: &mut egui::Ui) {
        self.model3d.quality_list(ui)
    }

    pub(in crate::ui) fn report_loaded_posts(&mut self, files: Vec<std::path::PathBuf>) {
        self.machining.report_loaded_posts(&mut self.work.notices, files)
    }

    pub(in crate::ui) fn load_template_dialog(&mut self) {
        self.machining.load_template_dialog(&mut self.work)
    }

    pub(in crate::ui) fn save_template_dialog(&mut self, only_selected: bool) {
        crate::ui::toolpaths::templates::saving::save_template_dialog(&mut self.work, only_selected)
    }

    pub(in crate::ui) fn open_tool_list(&mut self, target: Option<u8>) {
        self.machining.tool_list.open_tool_list(&self.work.doc, target)
    }

    pub(in crate::ui) fn tool_list(&mut self, ctx: &egui::Context) {
        self.machining.tool_list(&mut self.work, ctx)
    }

    pub(in crate::ui) fn open_array_form(&mut self) {
        self.machining.tp_tools.open_array_form(&self.work.doc)
    }

    pub(in crate::ui) fn paint_array_preview(&self, painter: &egui::Painter) {
        self.machining.tp_tools.paint_array_preview(&self.work.doc, &self.drawing.view2d, painter)
    }

    pub(in crate::ui) fn edit_toolpath(&mut self) {
        self.machining.edit_toolpath(&mut self.work)
    }

    pub(in crate::ui) fn keep_calculated(
        &mut self,
        results: Vec<(crate::cam::toolpath::Op, std::sync::Arc<Vec<crate::cam::toolpath::Move>>)>,
        editing: Option<usize>,
    ) {
        self.machining.keep_calculated(&mut self.work, &mut self.layout, results, editing)
    }

    pub(in crate::ui) fn material_accepted(&mut self, before: &crate::project::Doc) {
        self.machining.stale.material_accepted(&mut self.work, before)
    }

    pub(in crate::ui) fn group_visible_toolpaths(&mut self) {
        crate::ui::toolpaths::tpgroups::group_visible_toolpaths(&mut self.work)
    }

    pub(in crate::ui) fn set_group_optimized(&mut self, name: &str, on: bool) {
        crate::ui::toolpaths::tpgroups::optimized::set_group_optimized(&mut self.work, name, on)
    }

    pub(in crate::ui) fn optimized_for_output(&self, chosen: &[&crate::project::Toolpath]) -> Option<Vec<crate::project::Toolpath>> {
        self.machining.tp_list.optimized_for_output(&self.work.doc, chosen)
    }

    pub(in crate::ui) fn optimized_with_origin(
        &self,
        chosen: &[&crate::project::Toolpath],
    ) -> Option<Vec<(usize, crate::project::Toolpath)>> {
        self.machining.tp_list.optimized_with_origin(&self.work.doc, chosen)
    }
}
