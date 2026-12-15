//! The tool list's Import and Export buttons: Burin's own tool lists, tables of tools and other
//! programs' tool libraries read in, the list written out.

use crate::cam::toolpath::Tool;
use crate::ui::app::*;
use crate::ui::wide;
use egui::Ui;

impl ToolListState {
    /// Import, Export, and the unit of the tables that don't say theirs.
    pub(super) fn tool_import_export(&mut self, notices: &mut Notices, ui: &mut Ui, tools: &mut Vec<Tool>) {
        ui.horizontal(|ui| {
            let import = wide(ui, crate::i18n::tr("Import ..."), 106.0).on_hover_text(crate::i18n::tr(
                "Takes in the tools of a file: a tool list saved by Burin, a table of tools (CSV) or a tool library (JSON). \
                 A tool the list has already is not added twice.",
            ));
            if import.clicked() {
                self.import_file(notices, tools);
            }
            if wide(ui, crate::i18n::tr("Export ..."), 106.0).clicked() {
                export_file(notices, tools);
            }
        });
        ui.horizontal(|ui| {
            ui.label(crate::i18n::tr("Files without a unit are in"));
            ui.radio_value(&mut self.import_inch, false, "mm");
            ui.radio_value(&mut self.import_inch, true, crate::i18n::tr("inches"));
        });
    }

    /// The file chosen, read and added.
    fn import_file(&mut self, notices: &mut Notices, tools: &mut Vec<Tool>) {
        let Some(path) =
            crate::platform::FileDialog::new().add_filter(crate::i18n::tr("Tool list"), &["json", "csv", "tsv", "txt"]).pick_file()
        else {
            return;
        };
        match crate::platform::read(&path) {
            Ok(bytes) => self.take_in(notices, tools, &bytes),
            Err(e) => notices.message = Some(tf!("Could not read {}: {e}", path.display())),
        }
    }

    /// The tools of a file added to the list, but for those it has already; the status says how
    /// many came in and why others were left out.
    pub(in crate::ui) fn take_in(&mut self, notices: &mut Notices, tools: &mut Vec<Tool>, bytes: &[u8]) {
        match crate::import::tools::read(bytes, !self.import_inch) {
            Ok(mut read) => {
                let before = tools.len();
                notices.status = read.add_to(tools);
                if tools.len() > before {
                    self.index = before;
                    self.group_picked = None;
                }
            }
            Err(why) => notices.message = Some(why),
        }
    }
}

/// The list written to a file of Burin's own.
fn export_file(notices: &mut Notices, tools: &[Tool]) {
    let Some(path) =
        crate::platform::FileDialog::new().add_filter(crate::i18n::tr("Tool list"), &["json"]).set_file_name("tools.json").save_file()
    else {
        return;
    };
    if let Ok(text) = serde_json::to_string_pretty(&tools) {
        if let Err(e) = crate::platform::write(&path, text) {
            notices.message = Some(tf!("Could not write {}: {e}", path.display()));
        }
    }
}
