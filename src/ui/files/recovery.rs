//! A copy of work not yet saved, made every so often, so a crash can't take much with it. It's deleted
//! when the program closes normally, or once the work has been saved.

use crate::platform::Instant;
use crate::project::Doc;
use crate::ui::app::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// How often the copy is made when the person hasn't chosen, in seconds.
const COPY_EVERY_SECONDS: u64 = 120;

/// The copy's file, among the program's own data.
const COPY_FILE: &str = "recovery.burin";

/// The file beside the copy that holds the path of the project it is a copy of (empty for work
/// never saved).
const PROJECT_PATH_FILE: &str = "recovery-path.txt";

/// True while a copy is being written away from the window, so a second one doesn't start.
static WRITING_COPY: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Found {
    file: PathBuf,
    /// The project's own file, if it had one.
    pub project: Option<PathBuf>,
    pub saved_at: String,
}

/// The copy of unsaved work, kept in case Burin stops by itself.
#[derive(Default)]
pub(crate) struct RecoveryState {
    pub found: Option<Found>,
    at: Option<Instant>,
    pub every: Option<u64>,
    written: bool,
    /// The person put off deciding about the last copy: it stays as it is for next time.
    pub left: bool,
}

impl ProjectFiles {
    /// Called every frame: keeps the copy up to date, on another thread, and clears it once saved.
    pub(crate) fn keep_recovery(&mut self, work: &Work, model3d: &Model3d) {
        let Some(data) = self.data_dir.clone() else { return };
        // Waiting on an answer about the last copy: it mustn't be overwritten yet.
        if self.unsaved.found.is_some() || self.unsaved.left {
            return;
        }
        if !work.has_unsaved_work() {
            if self.unsaved.written {
                remove(&data);
                self.unsaved.written = false;
            }
            return;
        }
        let due = self.unsaved.at.get_or_insert_with(Instant::now).elapsed().as_secs() >= self.unsaved.every.unwrap_or(COPY_EVERY_SECONDS);
        if due && !WRITING_COPY.swap(true, Ordering::Relaxed) {
            self.unsaved.at = Some(Instant::now());
            self.unsaved.written = true;
            let (doc, project) = (work.doc.clone(), work.path.clone());
            let run = move || {
                if let Err(e) = write(&data, &doc, project.as_deref()) {
                    crate::ui::settings::tell(
                        "recovery",
                        tf!("Burin can't keep a copy of unsaved work on this computer ({}). Save often: after a crash, what wasn't saved would be lost.", e),
                    );
                }
                WRITING_COPY.store(false, Ordering::Relaxed);
            };
            if model3d.view.surface.in_background {
                crate::platform::spawn(run);
            } else {
                run();
            }
        }
    }
}

impl App {
    /// Back to where the work was: unsaved, and still under its own file's name.
    pub(crate) fn restore_recovery(&mut self, found: &Found) -> Result<(), String> {
        let text = crate::platform::read_to_string(&found.file).map_err(|e| e.to_string())?;
        let doc = Doc::from_text(&text).map_err(|why| why.say(&found.file))?;
        self.work.doc = doc;
        self.reset_state();
        self.layout.screen = Screen::Work;
        self.machining.recalculate_all(&mut self.work, &mut self.model3d);
        self.shape_windows.notice_missing_fonts(&self.work);
        self.work.path = found.project.clone();
        self.work.dirty = true;
        self.files.unsaved.written = true;
        self.work.notices.status = crate::i18n::tr("Work brought back. Save it to keep it.").into();
        Ok(())
    }
}

pub(crate) fn find(data: &Path) -> Option<Found> {
    let file = data.join(COPY_FILE);
    let modified = std::fs::metadata(&file).ok()?.modified().ok()?;
    let seconds = modified.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    let project = crate::platform::read_to_string(data.join(PROJECT_PATH_FILE))
        .ok()
        .filter(|p| !p.trim().is_empty())
        .map(|p| PathBuf::from(p.trim()));
    Some(Found { file, project, saved_at: crate::ui::crash::stamp(seconds) })
}

pub(crate) fn remove(data: &Path) {
    let _ = std::fs::remove_file(data.join(COPY_FILE));
    let _ = std::fs::remove_file(data.join(PROJECT_PATH_FILE));
}

/// Written beside it first, so that a crash while writing leaves the last good copy.
pub(crate) fn write(data: &Path, doc: &Doc, project: Option<&Path>) -> Result<(), String> {
    std::fs::create_dir_all(data).map_err(|e| e.to_string())?;
    let text = doc.to_text()?;
    let beside = data.join("recovery.saving");
    crate::platform::write(&beside, text).map_err(|e| e.to_string())?;
    std::fs::rename(&beside, data.join(COPY_FILE)).map_err(|e| e.to_string())?;
    crate::platform::write(data.join(PROJECT_PATH_FILE), project.map_or(String::new(), |p| p.to_string_lossy().to_string()))
        .map_err(|e| e.to_string())
}
