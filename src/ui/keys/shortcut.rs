//! `Shortcut`: a key with the modifiers held, as shown, saved and noticed.

use super::*;
use crate::i18n::tr;
use egui::{Event, InputState, Key};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::ui) struct Shortcut {
    pub(super) ctrl: bool,
    pub(super) shift: bool,
    pub(super) alt: bool,
    pub key: Key,
}

impl Shortcut {
    /// As it's shown, in the current language.
    pub(in crate::ui) fn text(self) -> String {
        let mut text = String::new();
        if self.ctrl {
            text.push_str("Ctrl+");
        }
        if self.shift {
            text.push_str(tr("Shift"));
            text.push('+');
        }
        if self.alt {
            text.push_str("Alt+");
        }
        text.push_str(match self.key {
            Key::Delete => tr("Delete"),
            Key::Backspace => tr("Backspace"),
            key => key.name(),
        });
        text
    }

    /// As it's kept in the file, the same in any language.
    pub(super) fn saved(self) -> String {
        format!(
            "{}{}{}{}",
            if self.ctrl { "ctrl+" } else { "" },
            if self.shift { "shift+" } else { "" },
            if self.alt { "alt+" } else { "" },
            self.key.name()
        )
    }

    pub(super) fn from_saved(text: &str) -> Option<Shortcut> {
        let mut s = plain(Key::A);
        let mut rest = text;
        loop {
            if let Some(after) = rest.strip_prefix("ctrl+") {
                s.ctrl = true;
                rest = after;
            } else if let Some(after) = rest.strip_prefix("shift+") {
                s.shift = true;
                rest = after;
            } else if let Some(after) = rest.strip_prefix("alt+") {
                s.alt = true;
                rest = after;
            } else {
                break;
            }
        }
        s.key = Key::from_name(rest)?;
        (!reserved(s.key)).then_some(s)
    }

    /// Whether this was pressed in this frame. The windowing library turns the usual clipboard keys
    /// into their own events, so those count as the keys they came from.
    pub(super) fn fired(self, input: &InputState) -> bool {
        input.events.iter().any(|event| match event {
            Event::Key { key, pressed: true, modifiers, .. } => {
                *key == self.key && modifiers.command == self.ctrl && modifiers.shift == self.shift && modifiers.alt == self.alt
            }
            Event::Copy => self == clipboard_key(input, Key::C),
            Event::Cut => self == clipboard_key(input, Key::X),
            Event::Paste(_) | Event::PasteImage(_) => self == clipboard_key(input, Key::V),
            _ => false,
        })
    }

    /// The first key pressed in this frame, for choosing a new one.
    pub(in crate::ui) fn pressed_now(input: &InputState) -> Option<Shortcut> {
        input.events.iter().find_map(|event| match event {
            Event::Key { key, pressed: true, repeat: false, modifiers, .. } => {
                Some(Shortcut { ctrl: modifiers.command, shift: modifiers.shift, alt: modifiers.alt, key: *key })
            }
            Event::Copy => Some(clipboard_key(input, Key::C)),
            Event::Cut => Some(clipboard_key(input, Key::X)),
            Event::Paste(_) | Event::PasteImage(_) => Some(clipboard_key(input, Key::V)),
            _ => None,
        })
    }
}

/// The key a clipboard event came from. It doesn't say about Shift, which is held or not at the time.
fn clipboard_key(input: &InputState, key: Key) -> Shortcut {
    if input.modifiers.shift {
        ctrl_shift(key)
    } else {
        ctrl(key)
    }
}

pub(super) const fn plain(key: Key) -> Shortcut {
    Shortcut { ctrl: false, shift: false, alt: false, key }
}

pub(super) const fn shift(key: Key) -> Shortcut {
    Shortcut { ctrl: false, shift: true, alt: false, key }
}

pub(super) const fn ctrl(key: Key) -> Shortcut {
    Shortcut { ctrl: true, shift: false, alt: false, key }
}

pub(super) const fn ctrl_shift(key: Key) -> Shortcut {
    Shortcut { ctrl: true, shift: true, alt: false, key }
}
