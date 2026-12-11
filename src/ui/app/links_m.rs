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

    pub(in crate::ui) fn open_machine_setup(&mut self) {
        self.machining.machines.open_machine_setup()
    }

    pub(in crate::ui) fn machine_setup_window(&mut self, ctx: &egui::Context) {
        self.machining.machine_setup_window(&mut self.work.notices, ctx)
    }

    pub(in crate::ui) fn report_loaded_posts(&mut self, files: Vec<std::path::PathBuf>) {
        self.machining.report_loaded_posts(&mut self.work.notices, files)
    }

    pub(in crate::ui) fn open_tool_list(&mut self, target: Option<u8>) {
        self.machining.tool_list.open_tool_list(&self.work.doc, target)
    }

    pub(in crate::ui) fn tool_list(&mut self, ctx: &egui::Context) {
        self.machining.tool_list(&mut self.work, ctx)
    }
}
