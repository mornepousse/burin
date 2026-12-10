//! The file that keeps the changed keys with the language.

use super::*;
use crate::i18n::{self, Lang};

/// What's kept between sessions.
pub(super) struct Preferences {
    pub(super) language: Option<Lang>,
    pub(super) keys: Keys,
}

/// Reads the file, and starts in the computer's language if none has been chosen yet.
pub(in crate::ui) fn load() -> Keys {
    if cfg!(test) {
        return Keys::default();
    }
    let text = crate::ui::settings::read("preferences.txt").unwrap_or_default();
    let prefs = from_text(&text);
    crate::set_language(prefs.language.unwrap_or_else(i18n::of_this_computer));
    prefs.keys
}

pub(in crate::ui) fn save(keys: Keys) {
    crate::ui::settings::write("preferences.txt", to_text(i18n::language(), keys));
}

pub(super) fn from_text(text: &str) -> Preferences {
    let mut prefs = Preferences { language: None, keys: Keys::default() };
    for line in text.lines() {
        let Some((name, value)) = line.split_once('=') else { continue };
        let (name, value) = (name.trim(), value.trim());
        if name == "language" {
            prefs.language = Lang::from_code(value);
        } else if let Some(action) = name.strip_prefix("key.") {
            prefs.keys.read_line(action, value);
        }
    }
    prefs
}

pub(super) fn to_text(language: Lang, keys: Keys) -> String {
    format!("language={}\n{}", language.code(), keys.to_text())
}
