//! The wordings of one language, by the English texts of the code.

use super::plural::PluralRule;
use super::po;
use std::collections::HashMap;

/// The wordings of one language.
#[derive(Default)]
pub(super) struct Wordings {
    /// By the English text (for one thing, when it changes with a number), one wording for each of
    /// the language's plurals.
    by_english: HashMap<String, Vec<String>>,
    plurals: PluralRule,
}

impl Wordings {
    /// Reads a language's file. What can't be read or has no wording yet is left out, and so stays in English.
    pub(super) fn read(file: &str) -> Wordings {
        let read = po::read(file);
        let plurals = read.header("Plural-Forms").and_then(PluralRule::read).unwrap_or_default();
        let usable = read.entries.into_iter().filter(po::Entry::is_ready);
        Wordings { by_english: usable.map(|e| (e.english, e.wordings)).collect(), plurals }
    }

    pub(super) fn of(&self, english: &str) -> Option<&str> {
        self.by_english.get(english)?.first().map(String::as_str)
    }

    /// The wording that goes with a number of things.
    pub(super) fn counted(&self, english_for_one: &str, number: u64) -> Option<&str> {
        let wordings = self.by_english.get(english_for_one)?;
        wordings.get(self.plurals.form(number)).or_else(|| wordings.last()).map(String::as_str)
    }
}
