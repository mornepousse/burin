//! `CodesState`: what the window keeps about codes.

use super::contents::ContentsForm;
use crate::codes::{Code, CodeKind};
use std::collections::HashMap;

/// The settings file that keeps the kinds used lately, one a line.
const RECENT_FILE: &str = "recent-codes.txt";
/// How many kinds used lately head the list.
const MOST_RECENT: usize = 5;

/// The kinds most people want, until some have been used.
pub(super) const COMMON: [CodeKind; 5] = [CodeKind::Qr, CodeKind::DataMatrix, CodeKind::Code128, CodeKind::Ean13, CodeKind::DotCode];

#[derive(Default)]
pub(crate) struct CodesState {
    /// What is searched for in the list of kinds.
    pub(super) search: String,
    /// The list is to be opened at the next frame.
    pub(super) open_list: bool,
    /// The kinds used lately, the last one first; None until they are read from the settings.
    recent: Option<Vec<CodeKind>>,
    /// The picture of each kind, made the first time its line shows.
    pub(super) pictures: HashMap<CodeKind, Option<egui::TextureHandle>>,
    /// What has been filled in for the contents of a code.
    pub(super) contents: ContentsForm,
    /// The picture of the code being made, and what it was made from.
    pub(super) preview: Option<(Code, egui::Vec2, Option<egui::TextureHandle>)>,
}

impl CodesState {
    /// Opens the list of kinds, `search` typed in it.
    pub(crate) fn open_list(&mut self, search: &str) {
        (self.open_list, self.search) = (true, search.into());
    }

    /// Fills in a person's details, for a code that says `text` until then.
    pub(crate) fn fill_in_contact(&mut self, text: &str, first: &str, last: &str, phone: &str) {
        self.contents.fill_in_contact(text, [first, last, phone].map(String::from));
    }

    pub(super) fn recent(&mut self) -> &[CodeKind] {
        self.recent.get_or_insert_with(|| {
            let kept = crate::ui::settings::read(RECENT_FILE).unwrap_or_default();
            let kind = |line: &str| CodeKind::ALL.into_iter().find(|k| name_kept(*k) == line);
            kept.lines().filter_map(kind).take(MOST_RECENT).collect()
        })
    }

    /// Puts a kind first among those used lately.
    pub(in crate::ui::drawing) fn note_used(&mut self, kind: CodeKind) {
        let mut list = self.recent().to_vec();
        list.retain(|k| *k != kind);
        list.insert(0, kind);
        list.truncate(MOST_RECENT);
        crate::ui::settings::write(RECENT_FILE, list.iter().map(|k| name_kept(*k)).collect::<Vec<_>>().join("\n"));
        self.recent = Some(list);
    }
}

/// How a kind is named in the settings, whatever the language.
fn name_kept(kind: CodeKind) -> String {
    format!("{kind:?}")
}
