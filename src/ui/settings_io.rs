//! What the program remembers between runs: clipart folders, the tool list, folded sections, recent files, and the machine file (post processor) list.

use crate::cam::toolpath::{self, Tool};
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

impl App {
    /// The name of an entry in the machine file list.
    pub(super) fn post_name(&self, i: usize) -> String {
        match (toolpath::POSTS.get(i), self.post_def(i)) {
            (Some(p), _) => p.0.to_string(),
            (None, Some(def)) => def.name.clone(),
            (None, None) => toolpath::POSTS[0].0.to_string(),
        }
    }

    pub(super) fn post_extension(&self, i: usize) -> String {
        match (toolpath::POSTS.get(i), self.post_def(i)) {
            (Some(p), _) => p.1.to_string(),
            (None, Some(def)) => def.extension.clone(),
            (None, None) => toolpath::POSTS[0].1.to_string(),
        }
    }

    /// How many entries the machine file list has: the formats written by Burin's own code, the
    /// files the person loaded, then the post processor files that come with Burin.
    pub(super) fn post_count(&self) -> usize {
        toolpath::POSTS.len() + self.machining.posts.loaded.len() + crate::cam::postp::library::library().len()
    }

    /// The post processor file behind entry `i`: one the person loaded or one that comes with
    /// Burin. None for the formats written by Burin's own code.
    pub(super) fn post_def(&self, i: usize) -> Option<&crate::cam::postp::PostDef> {
        let k = i.checked_sub(toolpath::POSTS.len())?;
        self.machining.posts.loaded.get(k).or_else(|| crate::cam::postp::library::library().get(k - self.machining.posts.loaded.len()))
    }

    /// Whether the chosen entry writes LinuxCNC's corner tolerance (`G64 P`): the plain G-code
    /// Burin writes itself, or a post processor file with the `[G64]` field.
    pub(super) fn post_takes_blend(&self) -> bool {
        toolpath::post_takes_blend(self.machining.posts.index)
            || self
                .post_def(self.machining.posts.index)
                .is_some_and(|d| d.blocks.values().flatten().any(|l| l.to_uppercase().contains("[G64]")))
    }

    /// Whether the chosen entry's files use arcs unless the person turns them off.
    pub(super) fn post_prefers_arcs(&self) -> bool {
        self.post_def(self.machining.posts.index).is_some_and(|d| d.arcs_at_first)
    }

    /// A machine file's text as the bytes the chosen entry is saved in.
    pub(super) fn machine_file_bytes(&self, text: String) -> Vec<u8> {
        match self.post_def(self.machining.posts.index) {
            Some(def) => def.file_bytes(text),
            None => text.into_bytes(),
        }
    }

    /// Whether entry `i` is a file the person loaded (and so can take out of the list).
    pub(super) fn is_loaded_post(&self, i: usize) -> bool {
        i.checked_sub(toolpath::POSTS.len()).is_some_and(|k| k < self.machining.posts.loaded.len())
    }

    /// The entries in the order the list shows them: Burin's own formats, those that come with it
    /// as files, then the person's.
    pub(super) fn post_order(&self) -> Vec<usize> {
        let own = toolpath::POSTS.len();
        let loaded = own..own + self.machining.posts.loaded.len();
        (0..own).chain(loaded.end..self.post_count()).chain(loaded).collect()
    }

    /// Adds post processor files. Returns how many loaded, and why the others didn't.
    pub(super) fn load_posts(&mut self, files: Vec<PathBuf>) -> (usize, Vec<String>) {
        let mut added = 0;
        let mut failed = Vec::new();
        for file in files {
            if self.machining.posts.loaded.iter().any(|p| p.source.as_ref() == Some(&file)) {
                continue;
            }
            match crate::cam::postp::PostDef::load(&file) {
                Ok(def) => {
                    self.machining.posts.loaded.push(def);
                    added += 1;
                }
                Err(e) => failed.push(format!(
                    "{}: {e}",
                    file.file_name().map_or_else(|| file.display().to_string(), |n| n.to_string_lossy().to_string())
                )),
            }
        }
        self.remember_posts();
        (added, failed)
    }

    /// Every .pp file in a folder.
    /// The post processors in a folder and the folders inside it.
    pub(super) fn post_files_in(dir: &std::path::Path) -> Vec<PathBuf> {
        let mut inner: Vec<PathBuf> =
            std::fs::read_dir(dir).map(|entries| entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default();
        inner.sort();
        let mut below: Vec<PathBuf> = inner.iter().flat_map(|d| App::post_files_in(d)).collect();
        let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
            .map(|entries| {
                entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("pp"))).collect()
            })
            .unwrap_or_default();
        files.sort();
        files.append(&mut below);
        files
    }

    pub(super) fn remove_selected_post(&mut self) {
        if let Some(k) = self.machining.posts.index.checked_sub(toolpath::POSTS.len()) {
            if k < self.machining.posts.loaded.len() {
                self.machining.posts.loaded.remove(k);
                self.machining.posts.index = 0;
                self.remember_posts();
            }
        }
    }

    /// Puts the chosen post processor first among the recent ones.
    pub(super) fn note_recent_post(&mut self) {
        let name = self.post_name(self.machining.posts.index);
        self.machining.posts.recent.retain(|n| *n != name);
        self.machining.posts.recent.insert(0, name);
        self.machining.posts.recent.truncate(5);
        crate::ui::settings::write("recent-posts.txt", self.machining.posts.recent.join("\n"));
    }

    /// The recent post processors still in the list: their places in it.
    pub(super) fn recent_post_places(&self) -> Vec<usize> {
        self.machining.posts.recent.iter().filter_map(|n| (0..self.post_count()).find(|i| self.post_name(*i) == *n)).collect()
    }

    /// Keeps the list for next time: the chosen name first, then the files.
    pub(super) fn remember_posts(&self) {
        let mut lines = vec![self.post_name(self.machining.posts.index)];
        lines.extend(self.machining.posts.loaded.iter().filter_map(|p| p.source.as_ref()).map(|p| p.display().to_string()));
        crate::ui::settings::write("post-processors.txt", lines.join("\n"));
    }

    /// Brings back the files loaded last time. Ones that have gone are skipped quietly.
    pub(super) fn restore_posts(&mut self) {
        if let Some(recent) = crate::ui::settings::read("recent-posts.txt") {
            self.machining.posts.recent = recent.lines().filter(|l| !l.is_empty()).take(5).map(str::to_string).collect();
            self.machining.posts.never_chosen &= self.machining.posts.recent.is_empty();
        }
        let Some(text) = crate::ui::settings::read("post-processors.txt") else { return };
        let mut lines = text.lines();
        let chosen = lines.next().unwrap_or_default().to_string();
        for line in lines {
            if let Ok(def) = crate::cam::postp::PostDef::load(std::path::Path::new(line)) {
                self.machining.posts.loaded.push(def);
            }
        }
        if let Some(i) = (0..self.post_count()).find(|i| self.post_name(*i) == chosen) {
            self.machining.posts.index = i;
            self.machining.output.arcs = self.post_prefers_arcs();
            self.machining.posts.never_chosen = false;
        }
    }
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
