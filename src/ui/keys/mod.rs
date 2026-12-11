//! The keyboard shortcuts, which can each be changed, and the file that keeps them with the language.

use crate::platform::places::Places;
use egui::Key;

mod action;
mod bindings;
mod file;
mod shortcut;
#[cfg(test)]
mod tests;

pub(super) use action::{action_name, all_actions, search_words, Action, SECTIONS};
use action::{ACTIONS, ACTION_COUNT};
pub(super) use bindings::Keys;
#[cfg(test)]
use file::{from_text, to_text};
pub(super) use file::{load, save};
pub(super) use shortcut::Shortcut;
use shortcut::{ctrl, ctrl_shift, plain, shift};

/// The preferences window, and changing a shortcut in it.
#[derive(Default)]
pub(super) struct PrefsState {
    pub open: bool,
    pub waiting: Option<crate::ui::keys::Action>,
    pub note: String,
    /// Words typed to find a shortcut in the preferences.
    pub filter: String,
    /// The folders file boxes open in, as last kept.
    pub folders: Option<Places>,
}

/// Keys with a use of their own: drawing a line, moving the selection, leaving a tool, moving between boxes.
pub(super) fn reserved(key: Key) -> bool {
    matches!(key, Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown | Key::Escape | Key::Enter | Key::Space | Key::Tab)
}
