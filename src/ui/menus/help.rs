//! The Help menu, and putting Burin in the desktop's applications menu.

use super::entry;
use crate::i18n::tr;
use crate::ui::app::*;
use egui::Ui;
use std::path::Path as FilePath;

impl App {
    pub(in crate::ui) fn help_menu(&mut self, ui: &mut Ui) {
        let help = ui.push_id(crate::ui::help::HELP_CONTENTS_COMMAND, |ui| entry(ui, "Help Contents", true, None)).inner;
        if help {
            self.help.open = true;
        }
        if entry(ui, "Keyboard Shortcuts", true, None) {
            self.help.prefs.open = true;
        }
        // Burin's own: a problem goes straight to the author (by the relay, or by mail), when this
        // copy knows where.
        if self.help.report.relay.is_some() {
            if entry(ui, "Report a Problem...", true, None) {
                self.open_feedback(ui.ctx(), None);
            }
        } else if self.help.report.address.is_some() && entry(ui, "Report a Problem by Mail...", true, None) {
            self.open_feedback(ui.ctx(), None);
        }
        if entry(ui, "Send Feedback...", true, None) {
            self.open_feedback(ui.ctx(), None);
        }
        if entry(ui, "Crash Reports...", true, None) {
            self.help.crashes.open = true;
        }
        if entry(ui, "Details for Support...", true, None) {
            self.help.support_open = true;
        }
        if cfg!(target_os = "linux") {
            if let Some(data) = crate::ui::linuxmenu::data_home() {
                let there = crate::ui::linuxmenu::installed_in(&data);
                let label = if there { "Remove from Applications Menu" } else { "Add to Applications Menu" };
                if entry(ui, label, true, None) {
                    self.applications_menu(&data, there);
                }
            }
        }
        ui.separator();
        if entry(ui, "About", true, None) {
            self.help.about_open = true;
        }
    }

    /// Puts Burin in the desktop's menu, or takes it out.
    fn applications_menu(&mut self, data: &FilePath, there: bool) {
        if there {
            crate::ui::linuxmenu::remove_from(data);
            crate::ui::linuxmenu::refresh(data);
            self.work.notices.status = tr("Burin is no longer in the applications menu.").into();
            return;
        }
        let Some(program) = crate::ui::linuxmenu::program_file() else { return };
        match crate::ui::linuxmenu::install_in(data, &program, include_bytes!("../../../release/burin.png")) {
            Ok(()) => {
                crate::ui::linuxmenu::refresh(data);
                self.work.notices.status =
                    tr("Burin is in the applications menu, and opens .burin files. If you move the program, add it again.").into();
            }
            Err(e) => self.work.notices.message = Some(e.to_string()),
        }
    }
}
