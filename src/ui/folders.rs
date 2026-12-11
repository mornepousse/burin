//! Where file boxes open, in the preferences.

use crate::i18n::tr;
use crate::platform::places::{self, Kind, Way};
use crate::ui::app::App;
use egui::{RichText, Ui};

/// The settings file that keeps the folders the file boxes open in.
const FOLDERS_FILE: &str = "folders.json";

impl App {
    /// Keeps the folders the file boxes open in when one has changed them, and follows the project
    /// about. The first time, they are as they were left.
    pub(super) fn follow_folders(&mut self) {
        if cfg!(test) {
            return;
        }
        places::set_project(self.work.path.as_deref());
        if self.help.prefs.folders.is_none() {
            if let Some(kept) = crate::ui::settings::read_json(FOLDERS_FILE) {
                places::set_places(kept);
            }
        }
        let now = places::places();
        if self.help.prefs.folders.as_ref() != Some(&now) {
            if self.help.prefs.folders.is_some() {
                crate::ui::settings::write_json(FOLDERS_FILE, &now);
            }
            self.help.prefs.folders = Some(now);
        }
    }

    pub(super) fn folder_choices(&mut self, ui: &mut Ui) {
        ui.label(RichText::new(tr("Where the boxes to open and save files start.")).size(11.5).color(crate::ui::theme::MUTED()));
        let mut now = places::places();
        let before = now.clone();
        egui::Grid::new("folders").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
            for kind in Kind::ALL {
                ui.label(kind.name());
                let mut way = now.way(kind);
                let mut pick = false;
                let said = match &way {
                    Way::Last => tr("The last folder used").to_string(),
                    Way::Project => tr("The project's folder").to_string(),
                    Way::Folder(f) => f.file_name().map_or_else(|| f.display().to_string(), |n| n.to_string_lossy().to_string()),
                };
                let shown = egui::ComboBox::from_id_salt(("folder", kind as u8)).selected_text(said).width(210.0).show_ui(ui, |ui| {
                    ui.selectable_value(&mut way, Way::Last, tr("The last folder used"));
                    ui.selectable_value(&mut way, Way::Project, tr("The project's folder"));
                    pick = ui.selectable_label(matches!(way, Way::Folder(_)), tr("Always the same folder...")).clicked();
                });
                if let Way::Folder(f) = &way {
                    shown.response.on_hover_text(f.display().to_string());
                }
                if pick {
                    if let Some(f) = crate::platform::FileDialog::new().pick_folder() {
                        way = Way::Folder(f);
                    }
                }
                now.ways.insert(kind, way);
                ui.end_row();
            }
        });
        now.ways.retain(|_, w| *w != Way::Last);
        if now.ways != before.ways {
            places::set_places(now);
        }
    }
}
