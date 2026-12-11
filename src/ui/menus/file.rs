//! The File menu, and what it does to the project's file: close, reopen, save under the next number.

use super::entry;
use crate::i18n::tr;
use crate::ui::app::*;
use crate::ui::keys::Action;
use egui::Ui;
use std::path::{Path as FilePath, PathBuf};

impl App {
    /// Back to the first screen, with no project open.
    pub(in crate::ui) fn close_project(&mut self) {
        self.new_file();
        self.drawing.left = LeftForm::None;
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

    /// Saves under the next number. A project with no file yet is named first.
    pub(in crate::ui) fn increment_and_save(&mut self) {
        match self.work.path.clone() {
            Some(path) => match incremented(&path) {
                Some(next) => {
                    if let Err(why) = self.save_to(next) {
                        self.work.notices.message = Some(why);
                    }
                }
                None => self.dialog_save(true),
            },
            None => self.dialog_save(true),
        }
    }

    /// Shows the folder where the program keeps its settings.
    fn open_settings_folder(&mut self) {
        if let Some(folder) = crate::ui::settings::folder() {
            self.show_folder(&folder);
        }
    }

    /// Opens a folder in the computer's own file window.
    pub(in crate::ui) fn show_folder(&mut self, folder: &std::path::Path) {
        if cfg!(test) {
            return;
        }
        // One that can't be made is said just below, when it can't be shown.
        let _ = crate::platform::create_folder(folder);
        let shower = if cfg!(windows) { "explorer" } else { "xdg-open" };
        if let Err(e) = std::process::Command::new(shower).arg(folder).spawn() {
            self.work.notices.message = Some(tf!("Could not open {}: {e}", folder.display()));
        }
    }

    pub(in crate::ui) fn file_menu(&mut self, ui: &mut Ui, work: bool) {
        self.file_project_items(ui, work);
        ui.separator();
        self.file_print_items(ui, work);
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
            self.dialog_save(false);
        }
        if entry(ui, "Save As...", work, Some(keys.text(Action::SaveAs))) {
            self.dialog_save(true);
        }
        if entry(ui, "Project Backups...", work, None) {
            self.files.backups_open = true;
        }
        if entry(ui, "Increment and Save", work, Some(keys.text(Action::IncrementSave))) {
            self.increment_and_save();
        }
    }

    /// Printing and its setup.
    fn file_print_items(&mut self, ui: &mut Ui, work: bool) {
        if entry(ui, "Print...", work, Some("Ctrl+P".into())) || entry(ui, "Print Preview", work, None) {
            self.print_drawing(ui.ctx());
        }
        let setup = ui.push_id(crate::ui::files::printing::PRINT_SETUP_COMMAND, |ui| entry(ui, "Print Setup...", work, None)).inner;
        if setup {
            self.files.print_setup_open = true;
        }
    }

    /// Import and Export, and the settings folder.
    fn file_exchange_items(&mut self, ui: &mut Ui, work: bool) {
        ui.add_enabled_ui(work, |ui| {
            ui.menu_button(tr("Import"), |ui| self.import_menu(ui));
            ui.menu_button(tr("Export"), |ui| {
                for (label, extension) in [("DXF", "dxf"), ("SVG", "svg"), ("EPS", "eps"), ("AI", "ai"), ("PDF", "pdf")] {
                    if entry(ui, label, true, None) {
                        self.export_drawing_as(extension);
                    }
                }
            });
        });
        if entry(ui, "About the import", self.files.import_notice.any(), None) {
            self.files.import_notice.show();
        }
        if entry(ui, "Open Settings Folder...", true, None) {
            self.open_settings_folder();
        }
    }

    /// The Import sub menu.
    fn import_menu(&mut self, ui: &mut Ui) {
        let keys = self.help.keys;
        if entry(ui, "Import any file...", true, Some(keys.text(Action::Import))) {
            self.dialog_import();
        }
        if entry(ui, "Import Bitmap / Trace...", true, None) {
            self.drawing.start_trace(&mut self.layout);
        }
        if entry(ui, "Import 3D Model (STL, OBJ)...", true, None) {
            self.drawing.dialog_import_model(&mut self.work, &mut self.layout);
        }
        if entry(ui, "3D Relief from Picture...", true, None) {
            self.drawing.dialog_relief_picture(&mut self.work, &mut self.layout);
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

/// The next name of a numbered project: a number after a hyphen, an underscore or a space goes up by
/// one, with no zeros kept in front, and any other name gets `_1`. Taken names are passed over, up to
/// a hundred of them. After that it gives up, and the project is named by hand.
pub(super) fn incremented(path: &FilePath) -> Option<PathBuf> {
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let digits = stem.chars().rev().take_while(char::is_ascii_digit).count();
    let (head, number) = stem.split_at(stem.len() - digits);
    let numbered = digits > 0 && head.chars().count() >= 2 && head.ends_with(|c: char| c == '-' || c == '_' || c.is_whitespace());
    let (head, mut n) = if numbered { (head.to_string(), number.parse::<u64>().unwrap_or(0) + 1) } else { (format!("{stem}_"), 1) };
    let extension = path.extension().map_or_else(|| "burin".to_string(), |e| e.to_string_lossy().into_owned());
    for _ in 0..=100 {
        let next = path.with_file_name(format!("{head}{n}.{extension}"));
        if !next.exists() {
            return Some(next);
        }
        n += 1;
    }
    None
}
