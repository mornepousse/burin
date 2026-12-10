//! `Keys`: the key each action has now.

use super::*;
use crate::i18n::tr;
use egui::InputState;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::ui) struct Keys([Option<Shortcut>; ACTION_COUNT]);

impl Keys {
    pub(in crate::ui) fn get(&self, action: Action) -> Option<Shortcut> {
        self.0[action as usize]
    }

    pub(in crate::ui) fn set(&mut self, action: Action, key: Option<Shortcut>) {
        self.0[action as usize] = key;
    }

    /// Its key as it's shown.
    pub(in crate::ui) fn text(&self, action: Action) -> String {
        self.get(action).map_or_else(|| tr("Not set").to_string(), Shortcut::text)
    }

    pub(in crate::ui) fn fired(&self, action: Action, input: &InputState) -> bool {
        self.get(action).is_some_and(|key| key.fired(input))
    }

    /// The other action this key already does.
    pub(in crate::ui) fn taken_by(&self, key: Shortcut, asking: Action) -> Option<Action> {
        ACTIONS.iter().map(|a| a.0).find(|a| *a != asking && self.get(*a) == Some(key))
    }

    /// Only what differs from the keys to begin with goes in the file.
    pub(super) fn to_text(self) -> String {
        let mut text = String::new();
        for (i, (_, name, _, first)) in ACTIONS.iter().enumerate() {
            if self.0[i] != *first {
                text.push_str(&format!("key.{name}={}\n", self.0[i].map_or("none".to_string(), Shortcut::saved)));
            }
        }
        text
    }

    pub(super) fn read_line(&mut self, name: &str, value: &str) {
        let Some(at) = ACTIONS.iter().position(|a| a.1 == name) else { return };
        if value == "none" {
            self.0[at] = None;
        } else if let Some(key) = Shortcut::from_saved(value) {
            self.0[at] = Some(key);
        }
    }
}

impl Default for Keys {
    fn default() -> Keys {
        let mut keys = [None; ACTION_COUNT];
        for (i, (action, _, _, key)) in ACTIONS.iter().enumerate() {
            debug_assert_eq!(*action as usize, i);
            keys[i] = *key;
        }
        Keys(keys)
    }
}
