//! Undo and redo, new, open and save a project, and the sample project.

use crate::project::Doc;
use crate::ui::app::*;
use std::path::PathBuf;

mod fresh;
mod history;
mod opening;

impl ProjectFiles {
    pub(crate) fn save_to(&mut self, work: &mut Work, path: PathBuf) -> Result<(), String> {
        let text = work.doc.to_text()?;
        if crate::platform::WEB {
            // A download: the browser keeps it, and there's nothing on disk to back up or replace.
            crate::platform::write(&path, text).map_err(|e| tf!("Could not save {}: {e}", path.display()))?;
            work.notices.status = tf!("Saved {}", path.display());
            work.path = Some(path);
            work.dirty = false;
            return Ok(());
        }
        // The version being replaced is kept first. If that fails, the save still goes ahead.
        let no_backup = self.backup_settings.backup_before_saving(&path, text.as_bytes());
        // Written beside it first: a full disk or a crash must not cost the copy already there.
        let beside = path.with_extension("burin-saving");
        let written = crate::platform::write(&beside, text).and_then(|()| std::fs::rename(&beside, &path));
        if let Err(e) = written {
            let _ = std::fs::remove_file(&beside);
            return Err(tf!("Could not save {}: {e}", path.display()));
        }
        work.notices.status = tf!("Saved {}", path.display());
        if let Some(why) = no_backup {
            work.notices.status = format!("{}. {why}", work.notices.status);
        }
        self.remember(path.clone());
        work.path = Some(path);
        work.dirty = false;
        Ok(())
    }
}

impl App {
    pub(crate) fn open_path(&mut self, path: PathBuf) -> Result<(), String> {
        if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("crv3d") || e.eq_ignore_ascii_case("crv")) {
            return self.open_project(&path);
        }
        let text = crate::platform::read_to_string(&path).map_err(|e| tf!("Could not open {}: {e}", path.display()))?;
        let mut doc = Doc::from_text(&text).map_err(|why| why.say(&path))?;
        let impossible = doc.leave_out_impossible();
        // Notes starting with a dot ask to be read each time the job is opened.
        self.files.notes_open = doc.notes.starts_with('.');
        self.work.doc = doc;
        self.reset_state();
        self.layout.screen = Screen::Work;
        self.machining.recalculate(&mut self.work, &mut self.model3d, false);
        self.shape_windows.notice_missing_fonts(&self.work);
        self.work.notices.status = tf!("Opened {}", path.display());
        if impossible > 0 {
            self.work.notices.status = format!(
                "{} {}",
                self.work.notices.status,
                tn!(
                    impossible,
                    "{} shape with impossible coordinates was left out (the file may be damaged).",
                    "{} shapes with impossible coordinates were left out (the file may be damaged).",
                    impossible
                )
            );
        }
        self.files.remember(path.clone());
        self.work.path = Some(path);
        Ok(())
    }
}
