//! Earlier versions of a project, kept beside it each time it's saved, in a `<project>-backups`
//! folder. Each version is a plain `.burin` that opens as it is, a version the same as the last isn't
//! kept twice, and old ones are thinned out by age rather than cut at a count, so last week stays as
//! well as the last hour.

use crate::i18n::tr;
use crate::project::Doc;
use crate::ui::app::*;
use crate::ui::dialog;
use egui::RichText;
use std::path::{Path, PathBuf};

#[cfg(test)]
mod tests;
mod versions;

pub(crate) use versions::keep_before_saving;
pub(crate) use versions::list;

/// The end of a project file's name, without the dot.
const PROJECT_EXTENSION: &str = "burin";

/// A day, in seconds.
const DAY_SECONDS: u64 = 86400;

/// The most the versions of one project may take together, to start with, in megabytes.
const DEFAULT_MOST_MB: u64 = 200;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Settings {
    pub on: bool,
    /// The most the versions of one project may take together.
    pub most_mb: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { on: true, most_mb: DEFAULT_MOST_MB }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Version {
    pub file: PathBuf,
    /// Seconds since 1970, universal time, from its name.
    time: u64,
    size: u64,
}

pub(crate) fn load_settings() -> Settings {
    let text = crate::ui::settings::read("backups.txt").unwrap_or_default();
    let mut s = Settings::default();
    for line in text.lines() {
        match line.split_once('=').map(|(k, v)| (k.trim(), v.trim())) {
            Some(("on", v)) => s.on = v != "no",
            Some(("most_mb", v)) => s.most_mb = v.parse().unwrap_or(DEFAULT_MOST_MB).max(1),
            _ => {}
        }
    }
    s
}

fn save_settings(s: Settings) {
    crate::ui::settings::write("backups.txt", format!("on={}\nmost_mb={}\n", if s.on { "yes" } else { "no" }, s.most_mb));
}

fn folder_for(project: &Path) -> PathBuf {
    let stem = project.file_stem().map_or_else(|| "project".to_string(), |s| s.to_string_lossy().to_string());
    project.with_file_name(format!("{stem}-backups"))
}

/// "5 minutes ago" and the like.
fn how_long_ago(seconds: u64) -> String {
    match seconds {
        s if s < 60 => tr("just now").to_string(),
        s if s < 3600 => tf!("{} min ago", s / 60),
        s if s < DAY_SECONDS => tf!("{} h ago", s / 3600),
        s => tn!(s / DAY_SECONDS, "{} day ago", "{} days ago", s / DAY_SECONDS),
    }
}

impl App {
    /// Called just before the project's file is written.
    pub(super) fn backup_before_saving(&mut self, path: &Path, new: &[u8]) -> Option<String> {
        match keep_before_saving(path, new, crate::platform::seconds_now(), self.files.backup_settings) {
            Ok(_) => None,
            Err(e) => Some(tf!("No backup could be kept: {}", e)),
        }
    }

    /// Opens a version as the project not yet saved: saving puts it back, after keeping what's there.
    fn open_version(&mut self, version: &Version) -> Result<(), String> {
        let project = self.work.path.clone();
        let text = crate::platform::read_to_string(&version.file).map_err(|e| e.to_string())?;
        let doc = Doc::from_text(&text).map_err(|why| why.say(&version.file))?;
        self.work.checkpoint();
        self.work.doc = doc;
        self.reset_state();
        self.layout.screen = Screen::Work;
        self.recalculate_all();
        self.shape_windows.notice_missing_fonts(&self.work);
        self.work.path = project;
        self.work.dirty = true;
        self.work.notices.status = tf!(
            "The version from {} is open. Saving makes it the project again; what was saved before is kept as a backup.",
            crate::ui::crash::stamp(version.time)
        );
        Ok(())
    }

    pub(crate) fn backups_window(&mut self, ctx: &egui::Context) {
        if !self.files.backups_open {
            return;
        }
        let mut open = true;
        let mut chosen = None;
        let versions = self.work.path.as_deref().map(list).unwrap_or_default();
        let now = crate::platform::seconds_now();
        dialog::tool_window(ctx, tr("Project Backups"), "backups", &mut open).resizable(true).default_width(520.0).show(ctx, |ui| {
            self.backup_settings_fields(ui);
            ui.separator();
            self.backup_list(ui, &versions, now, &mut chosen);
            if let Some(project) = &self.work.path {
                let folder = folder_for(project);
                if folder.is_dir() && ui.button(tr("Show the Folder")).clicked() {
                    let address = folder.to_string_lossy().replace('\\', "/").replace(' ', "%20");
                    let slash = if address.starts_with('/') { "" } else { "/" };
                    ui.ctx().open_url(egui::OpenUrl::new_tab(format!("file://{slash}{address}")));
                }
            }
        });
        self.files.backups_open = open;
        if let Some(v) = chosen {
            // Work not saved would go: asked about in the usual way first.
            if self.work.has_unsaved_work() {
                self.work.notices.message =
                    Some(tr("Save or undo your changes first: opening a version replaces what's on screen.").into());
            } else if let Err(why) = self.open_version(&v) {
                self.work.notices.message = Some(why);
            } else {
                self.files.backups_open = false;
            }
        }
    }

    /// Whether earlier versions are kept, and how much room they may take.
    fn backup_settings_fields(&mut self, ui: &mut egui::Ui) {
        let mut s = self.files.backup_settings;
        ui.checkbox(&mut s.on, tr("Keep the earlier version each time a project is saved"));
        ui.horizontal(|ui| {
            ui.label(tr("At most, for each project (MB)"));
            let mut most = s.most_mb as usize;
            if crate::ui::count_box(ui, &mut most, 60.0) {
                s.most_mb = most.clamp(10, 10000) as u64;
            }
        });
        if s != self.files.backup_settings {
            self.files.backup_settings = s;
            save_settings(s);
        }
        ui.label(RichText::new(tr("They go in a folder beside the project. Every version from the last hour is kept, then one an hour for a day, one a day for a month, and one a week after that.")).size(12.0).color(crate::ui::theme::MUTED()));
    }

    /// The project's earlier versions, newest first, each with its button to open it.
    fn backup_list(&self, ui: &mut egui::Ui, versions: &[Version], now: u64, chosen: &mut Option<Version>) {
        match &self.work.path {
            None => {
                ui.label(tr("Save the project first: its backups are kept beside its file."));
            }
            Some(_) if versions.is_empty() => {
                ui.label(tr("No backups yet: the first is kept the next time this project is saved."));
            }
            Some(_) => {
                egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                    egui::Grid::new("backup-list").num_columns(4).spacing([14.0, 6.0]).show(ui, |ui| {
                        for v in versions {
                            ui.label(how_long_ago(now.saturating_sub(v.time)));
                            ui.label(
                                RichText::new(format!("{} UTC", &crate::ui::crash::stamp(v.time)[..16])).color(crate::ui::theme::MUTED()),
                            );
                            ui.label(tf!("{:.1} MB", v.size as f64 / 1_048_576.0));
                            if ui.button(tr("Open This Version")).clicked() {
                                *chosen = Some(v.clone());
                            }
                            ui.end_row();
                        }
                    });
                });
            }
        }
    }
}
