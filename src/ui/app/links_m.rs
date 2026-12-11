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

    pub(in crate::ui) fn open_inlay(&mut self) {
        self.machining.tp_tools.open_inlay(&self.work.doc)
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
