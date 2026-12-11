//! `PostsState`: the list of machine file formats, kept between sessions.

use crate::cam::toolpath;
use std::path::PathBuf;

/// The post processors: the formats machine files are written in.
pub(in crate::ui) struct PostsState {
    pub index: usize,
    /// No post processor has ever been chosen on this computer: the first machine file waits for
    /// one, rather than being written for a machine picked by default.
    pub never_chosen: bool,
    /// Post processor files the user has loaded; they follow the built-in formats in the list.
    pub loaded: Vec<crate::cam::postp::PostDef>,
    /// The post processors chosen last, newest first (5 at most), at the top of the list.
    pub recent: Vec<String>,
}

impl Default for PostsState {
    fn default() -> Self {
        PostsState {
            // The first of the list that writes millimetres.
            index: usize::from(!cfg!(test)),
            never_chosen: !cfg!(test),
            loaded: Vec::new(),
            recent: Vec::new(),
        }
    }
}

impl PostsState {
    /// The name of an entry in the machine file list.
    pub(in crate::ui) fn name(&self, i: usize) -> String {
        match (toolpath::POSTS.get(i), self.def(i)) {
            (Some(p), _) => p.0.to_string(),
            (None, Some(def)) => def.name.clone(),
            (None, None) => toolpath::POSTS[0].0.to_string(),
        }
    }

    pub(in crate::ui) fn extension(&self, i: usize) -> String {
        match (toolpath::POSTS.get(i), self.def(i)) {
            (Some(p), _) => p.1.to_string(),
            (None, Some(def)) => def.extension.clone(),
            (None, None) => toolpath::POSTS[0].1.to_string(),
        }
    }

    /// How many entries the machine file list has: the formats written by Burin's own code, the
    /// files the person loaded, then the post processor files that come with Burin.
    pub(in crate::ui) fn count(&self) -> usize {
        toolpath::POSTS.len() + self.loaded.len() + crate::cam::postp::library::library().len()
    }

    /// The post processor file behind entry `i`: one the person loaded or one that comes with
    /// Burin. None for the formats written by Burin's own code.
    pub(in crate::ui) fn def(&self, i: usize) -> Option<&crate::cam::postp::PostDef> {
        let k = i.checked_sub(toolpath::POSTS.len())?;
        self.loaded.get(k).or_else(|| crate::cam::postp::library::library().get(k - self.loaded.len()))
    }

    /// Whether the chosen entry writes LinuxCNC's corner tolerance (`G64 P`): the plain G-code
    /// Burin writes itself, or a post processor file with the `[G64]` field.
    pub(in crate::ui) fn takes_blend(&self) -> bool {
        toolpath::post_takes_blend(self.index)
            || self.def(self.index).is_some_and(|d| d.blocks.values().flatten().any(|l| l.to_uppercase().contains("[G64]")))
    }

    /// Whether the chosen entry's files use arcs unless the person turns them off.
    pub(in crate::ui) fn prefers_arcs(&self) -> bool {
        self.def(self.index).is_some_and(|d| d.arcs_at_first)
    }

    /// A machine file's text as the bytes the chosen entry is saved in.
    pub(in crate::ui) fn file_bytes(&self, text: String) -> Vec<u8> {
        match self.def(self.index) {
            Some(def) => def.file_bytes(text),
            None => text.into_bytes(),
        }
    }

    /// Whether entry `i` is a file the person loaded (and so can take out of the list).
    pub(in crate::ui) fn is_loaded(&self, i: usize) -> bool {
        i.checked_sub(toolpath::POSTS.len()).is_some_and(|k| k < self.loaded.len())
    }

    /// The entries in the order the list shows them: Burin's own formats, those that come with it
    /// as files, then the person's.
    pub(in crate::ui) fn order(&self) -> Vec<usize> {
        let own = toolpath::POSTS.len();
        let loaded = own..own + self.loaded.len();
        (0..own).chain(loaded.end..self.count()).chain(loaded).collect()
    }

    /// Adds post processor files. Returns how many loaded, and why the others didn't.
    pub(in crate::ui) fn load(&mut self, files: Vec<PathBuf>) -> (usize, Vec<String>) {
        let mut added = 0;
        let mut failed = Vec::new();
        for file in files {
            if self.loaded.iter().any(|p| p.source.as_ref() == Some(&file)) {
                continue;
            }
            match crate::cam::postp::PostDef::load(&file) {
                Ok(def) => {
                    self.loaded.push(def);
                    added += 1;
                }
                Err(e) => failed.push(format!(
                    "{}: {e}",
                    file.file_name().map_or_else(|| file.display().to_string(), |n| n.to_string_lossy().to_string())
                )),
            }
        }
        self.remember();
        (added, failed)
    }

    /// The post processors in a folder and the folders inside it.
    pub(in crate::ui) fn files_in(dir: &std::path::Path) -> Vec<PathBuf> {
        let mut inner: Vec<PathBuf> =
            std::fs::read_dir(dir).map(|entries| entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default();
        inner.sort();
        let mut below: Vec<PathBuf> = inner.iter().flat_map(|d| PostsState::files_in(d)).collect();
        let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
            .map(|entries| {
                entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("pp"))).collect()
            })
            .unwrap_or_default();
        files.sort();
        files.append(&mut below);
        files
    }

    pub(in crate::ui) fn remove_selected(&mut self) {
        if let Some(k) = self.index.checked_sub(toolpath::POSTS.len()) {
            if k < self.loaded.len() {
                self.loaded.remove(k);
                self.index = 0;
                self.remember();
            }
        }
    }

    /// Puts the chosen post processor first among the recent ones.
    pub(in crate::ui) fn note_recent(&mut self) {
        let name = self.name(self.index);
        self.recent.retain(|n| *n != name);
        self.recent.insert(0, name);
        self.recent.truncate(5);
        crate::ui::settings::write("recent-posts.txt", self.recent.join("\n"));
    }

    /// The recent post processors still in the list: their places in it.
    pub(in crate::ui) fn recent_places(&self) -> Vec<usize> {
        self.recent.iter().filter_map(|n| (0..self.count()).find(|i| self.name(*i) == *n)).collect()
    }

    /// Keeps the list for next time: the chosen name first, then the files.
    pub(in crate::ui) fn remember(&self) {
        let mut lines = vec![self.name(self.index)];
        lines.extend(self.loaded.iter().filter_map(|p| p.source.as_ref()).map(|p| p.display().to_string()));
        crate::ui::settings::write("post-processors.txt", lines.join("\n"));
    }

    /// Brings back the files loaded last time, and the entry chosen. Ones that have gone are skipped
    /// quietly. True when the entry chosen last time is in use again.
    pub(in crate::ui) fn restore(&mut self) -> bool {
        if let Some(recent) = crate::ui::settings::read("recent-posts.txt") {
            self.recent = recent.lines().filter(|l| !l.is_empty()).take(5).map(str::to_string).collect();
            self.never_chosen &= self.recent.is_empty();
        }
        let Some(text) = crate::ui::settings::read("post-processors.txt") else { return false };
        let mut lines = text.lines();
        let chosen = lines.next().unwrap_or_default().to_string();
        for line in lines {
            if let Ok(def) = crate::cam::postp::PostDef::load(std::path::Path::new(line)) {
                self.loaded.push(def);
            }
        }
        let Some(i) = (0..self.count()).find(|i| self.name(*i) == chosen) else { return false };
        self.index = i;
        self.never_chosen = false;
        true
    }
}
