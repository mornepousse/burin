//! What the program remembers between runs: clipart folders, the tool list, folded sections, recent files. The machine files' list is kept by `PostsState`.

use crate::cam::toolpath::Tool;
use crate::ui::app::*;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// How many recently opened files are kept.
pub(super) const RECENT_FILES: usize = 4;

/// This computer's tool list: the tools and their groups, kept each time the tool list is accepted
/// and given to every new job.
#[derive(Serialize, Deserialize)]
struct KeptTools {
    tools: Vec<Tool>,
    #[serde(default)]
    groups: Vec<String>,
}

pub(super) fn load_clip_folders() -> Vec<PathBuf> {
    crate::ui::settings::read("clipart-folders.txt")
        .map(|s| s.lines().map(PathBuf::from).filter(|p| p.is_dir()).collect())
        .unwrap_or_default()
}

pub(super) fn save_clip_folders(folders: &[PathBuf]) {
    let lines: Vec<String> = folders.iter().map(|p| p.display().to_string()).collect();
    crate::ui::settings::write("clipart-folders.txt", lines.join("\n"));
}

pub(super) fn saved_tools() -> Option<(Vec<Tool>, Vec<String>)> {
    let kept: KeptTools = crate::ui::settings::read_json("tools.json")?;
    (!kept.tools.is_empty()).then_some((kept.tools, kept.groups))
}

impl App {
    /// Keeps the tool list for this computer: new jobs start with it.
    pub(super) fn remember_tools(&self) {
        let kept = KeptTools { tools: self.work.doc.tools.clone(), groups: self.work.doc.tool_groups.clone() };
        crate::ui::settings::write_json("tools.json", &kept);
    }

    /// At start, before any job: the tool list kept on this computer.
    pub(super) fn restore_tools(&mut self) {
        if let Some((tools, groups)) = saved_tools() {
            (self.work.doc.tools, self.work.doc.tool_groups) = (tools, groups);
        }
    }
}

pub(super) fn load_folded() -> Vec<String> {
    let text = crate::ui::settings::read("folded-sections.txt").unwrap_or_default();
    text.lines().filter(|l| !l.is_empty()).map(str::to_string).collect()
}

/// Remembers which sections are folded away for next time.
pub(super) fn save_folded(folded: &[String]) {
    crate::ui::settings::write("folded-sections.txt", folded.join("\n"));
}

pub(super) fn load_recent() -> Vec<PathBuf> {
    crate::ui::settings::read("recent.txt")
        .map(|s| s.lines().map(PathBuf::from).filter(|p| p.exists()).take(RECENT_FILES).collect())
        .unwrap_or_default()
}
