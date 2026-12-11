//! The File menu, and what it does to the project's file: close, reopen, save under the next number.

use super::entry;
use crate::i18n::tr;
use crate::ui::app::*;
use crate::ui::files::exporting;
use crate::ui::files::printing::PRINT_SETUP_COMMAND;
use crate::ui::folders;
use crate::ui::keys::Action;
use egui::Ui;
use std::path::PathBuf;

impl App {
    /// Back to the first screen, with no project open.
    pub(in crate::ui) fn close_project(&mut self) {
        self.new_file();
        self.drawing.in_hand.form = LeftForm::None;
        self.layout.screen = Screen::Start;
        self.work.path = None;
        self.work.dirty = false;
    }

    /// Asks first if there's work to lose, as opening any other project does.
    fn open_recent(&mut self, path: PathBuf) {
        self.files.recent_wanted = Some(path);
        self.leave_for(Leave::Recent);
    }

    pub(in crate::ui) fn open_recent_wanted(&mut self) {
        if let Some(path) = self.files.recent_wanted.take() {
            if let Err(why) = self.open_path(path) {
                self.work.notices.message = Some(why);
            }
        }
    }

    pub(in crate::ui) fn file_menu(&mut self, ui: &mut Ui, work: bool) {
        self.file_project_items(ui, work);
        ui.separator();
        file_print_items(&mut self.files, &mut self.work, ui, work);
        ui.separator();
        self.file_exchange_items(ui, work);
        ui.separator();
        self.recent_files_menu(ui);
        ui.separator();
        // The Edit menu has this once there's a project.
        if !work && entry(ui, "Preferences...", true, None) {
            self.help.prefs.open = true;
        }
        if ui.button(tr("Exit")).clicked() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// New, open, close, and the ways to save.
    fn file_project_items(&mut self, ui: &mut Ui, work: bool) {
        let keys = self.help.keys;
        if entry(ui, "New", true, Some(keys.text(Action::New))) {
            self.leave_for(Leave::New);
        }
        if entry(ui, "Open...", true, Some(keys.text(Action::Open))) {
            self.leave_for(Leave::Open);
        }
        self.template_menu(ui, work);
        if entry(ui, "Close", work, None) {
            self.leave_for(Leave::ToStart);
        }
        if entry(ui, "Save", work, Some(keys.text(Action::Save))) {
            self.files.dialog_save(&mut self.work, false);
        }
        if entry(ui, "Save As...", work, Some(keys.text(Action::SaveAs))) {
            self.files.dialog_save(&mut self.work, true);
        }
        if entry(ui, "Project Backups...", work, None) {
            self.files.backups_open = true;
        }
        if entry(ui, "Increment and Save", work, Some(keys.text(Action::IncrementSave))) {
            self.files.increment_and_save(&mut self.work);
        }
    }

    /// Import and Export, and the settings folder.
    fn file_exchange_items(&mut self, ui: &mut Ui, work: bool) {
        ui.add_enabled_ui(work, |ui| {
            ui.menu_button(tr("Import"), |ui| self.import_menu(ui));
            ui.menu_button(tr("Export"), |ui| {
                for (label, extension) in [("DXF", "dxf"), ("SVG", "svg"), ("EPS", "eps"), ("AI", "ai"), ("PDF", "pdf")] {
                    if entry(ui, label, true, None) {
                        exporting::export_drawing_as(&mut self.work, extension);
                    }
                }
            });
        });
        if entry(ui, "About the import", self.files.import_notice.any(), None) {
            self.files.import_notice.show();
        }
        if entry(ui, "Open Settings Folder...", true, None) {
            folders::open_settings_folder(&mut self.work.notices);
        }
    }

    /// The Import sub menu.
    fn import_menu(&mut self, ui: &mut Ui) {
        let keys = self.help.keys;
        if entry(ui, "Import any file...", true, Some(keys.text(Action::Import))) {
            self.dialog_import();
        }
        if entry(ui, "Import Bitmap / Trace...", true, None) {
            self.drawing.in_hand.start_trace(&mut self.layout);
        }
        if entry(ui, "Import 3D Model (STL, OBJ)...", true, None) {
            self.drawing.in_hand.form.dialog_import_model(&mut self.work, &mut self.layout);
        }
        if entry(ui, "3D Relief from Picture...", true, None) {
            self.drawing.in_hand.form.dialog_relief_picture(&mut self.work, &mut self.layout);
        }
        if entry(ui, "Import Toolpaths from Other Programs...", true, None) {
            self.machining.import_toolpath_dialog(&mut self.work, &mut self.layout);
        }
    }

    /// The Recent Files sub menu.
    fn recent_files_menu(&mut self, ui: &mut Ui) {
        ui.add_enabled_ui(!self.files.recent.is_empty(), |ui| {
            ui.menu_button(tr("Recent Files"), |ui| {
                for path in self.files.recent.clone() {
                    let name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
                    if ui.button(name).on_hover_text(path.display().to_string()).clicked() {
                        ui.close();
                        self.open_recent(path);
                    }
                }
            });
        });
    }
}

/// Printing and its setup.
fn file_print_items(files: &mut ProjectFiles, work: &mut Work, ui: &mut Ui, has_project: bool) {
    if entry(ui, "Print...", has_project, Some("Ctrl+P".into())) || entry(ui, "Print Preview", has_project, None) {
        files.print_drawing(work, ui.ctx());
    }
    let setup = ui.push_id(PRINT_SETUP_COMMAND, |ui| entry(ui, "Print Setup...", has_project, None)).inner;
    if setup {
        files.print_setup_open = true;
    }
}
