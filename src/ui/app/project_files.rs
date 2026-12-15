//! `ProjectFiles`: what surrounds the project's file.

use super::{load_recent, Leave, RECENT_FILES};
use crate::ui::files::backups::Settings;
use crate::ui::files::import_notice::ImportNotice;
use crate::ui::files::printing::PrintSetup;
use crate::ui::files::projtemplates::TemplateState;
use crate::ui::files::recovery::RecoveryState;
use crate::ui::thumbs::Thumb;
use std::path::PathBuf;

/// What surrounds the project's file: the recent projects and the start screen, templates, the copies
/// kept in case of trouble, importing, printing, the notes. The project open now and its path are
/// in `Work`.
pub(in crate::ui) struct ProjectFiles {
    /// The projects opened last, newest first.
    pub recent: Vec<PathBuf>,
    /// A recent project clicked, opened once unsaved work is seen to.
    pub recent_wanted: Option<PathBuf>,
    /// Recent projects' small drawings for the start screen, read once each.
    pub thumbs: std::collections::HashMap<PathBuf, Option<Thumb>>,
    /// The picture on the first screen, once it has been shown.
    pub start_logo: Option<(bool, egui::TextureHandle)>,
    /// Waiting for an answer about unsaved work before doing this.
    pub leave: Option<Leave>,
    /// The projects kept as templates.
    pub project_templates: TemplateState,
    /// What there is to say of the files just imported.
    pub import_notice: ImportNotice,
    /// The copy of unsaved work, kept in case Burin stops by itself.
    pub unsaved: RecoveryState,
    /// How many earlier versions are kept beside each project.
    pub backup_settings: Settings,
    /// The window that lists the earlier versions is open.
    pub backups_open: bool,
    /// Files chosen in the web version waiting to be opened, and whether the note saying so has
    /// been shown: the browser has one thread, so it opens them on the frame after the note.
    pub web_opening: Vec<PathBuf>,
    /// Frames the note has been drawn: a window shows on its second.
    pub web_opening_shown: u8,
    /// The parts being built into a SolidCraft design, in the background.
    pub solidcraft_job: Option<std::sync::mpsc::Receiver<Result<PathBuf, String>>>,
    /// How the drawing is printed. Kept for the session.
    pub print_setup: PrintSetup,
    /// The printing window is open.
    pub print_setup_open: bool,
    /// The project's notes are open.
    pub notes_open: bool,
    /// Where reports and the copy of unsaved work are kept. None in tests and pictures.
    pub data_dir: Option<PathBuf>,
    /// New jobs start in millimetres. The tests' numbers are written in inches, so they ask for that.
    pub metric_by_default: bool,
    /// The name of the file this unsaved project came from (a .crv3d, a drawing), offered when
    /// it is first saved: `panel.crv3d` is offered as `panel.burin`.
    pub came_from: Option<String>,
    /// The other projects open at once, one tab each.
    pub open: super::OpenProjects,
}

impl Default for ProjectFiles {
    fn default() -> Self {
        ProjectFiles {
            recent: load_recent(),
            recent_wanted: None,
            thumbs: std::collections::HashMap::new(),
            start_logo: None,
            leave: None,
            project_templates: Default::default(),
            import_notice: Default::default(),
            unsaved: Default::default(),
            backup_settings: crate::ui::files::backups::load_settings(),
            backups_open: false,
            web_opening: Vec::new(),
            web_opening_shown: 0,
            solidcraft_job: None,
            print_setup: Default::default(),
            print_setup_open: false,
            notes_open: false,
            data_dir: None,
            metric_by_default: true,
            came_from: None,
            open: Default::default(),
        }
    }
}

impl ProjectFiles {
    /// What the web version is busy with, to show at the bottom while it lasts: the browser's file
    /// picker, a file it reads, or a file being opened.
    pub(in crate::ui) fn busy(&self) -> Option<String> {
        if let Some(path) = self.web_opening.first() {
            let name = path.file_name().map_or(String::new(), |n| n.to_string_lossy().to_string());
            return Some(tf!("Opening {}...", name));
        }
        match crate::platform::waiting()? {
            crate::platform::Waiting::Choice => Some(crate::i18n::tr("Waiting for the file you choose...").to_string()),
            crate::platform::Waiting::Reading => Some(crate::i18n::tr("Reading the file...").to_string()),
        }
    }

    /// Puts a project first among the recent ones.
    pub(in crate::ui) fn remember(&mut self, path: PathBuf) {
        self.recent.retain(|p| *p != path);
        self.recent.insert(0, path);
        self.recent.truncate(RECENT_FILES);
        let lines: Vec<String> = self.recent.iter().map(|p| p.display().to_string()).collect();
        crate::ui::settings::write("recent.txt", lines.join("\n"));
    }
}
