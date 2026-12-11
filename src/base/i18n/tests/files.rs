//! The languages' files are as they should be.

use super::*;
use crate::base::i18n::list::LANGUAGES;
use crate::base::i18n::po::{self, Entry};
use crate::base::i18n::template::pieces;
use crate::base::i18n::wordings::Wordings;
use std::collections::HashSet;

/// Every language's file, read, with its name.
fn files() -> impl Iterator<Item = (&'static str, po::Po)> {
    LANGUAGES.iter().filter(|(code, ..)| *code != Lang::english().code()).map(|(_, name, file)| (*name, po::read(file)))
}

/// Every entry of every language, with the language's name.
fn entries() -> impl Iterator<Item = (&'static str, Entry)> {
    files().flat_map(|(name, file)| file.entries.into_iter().map(move |e| (name, e)))
}

fn blanks(text: &str) -> Vec<&str> {
    let mut blanks = pieces(text).1;
    blanks.sort_unstable();
    blanks
}

/// The spaces a text starts and ends with: it may be put beside another.
fn edges(text: &str) -> [&str; 2] {
    let inside = text.trim();
    let start = text.find(inside).unwrap_or(0);
    [&text[..start], &text[start + inside.len()..]]
}

#[test]
fn every_file_is_read_whole() {
    for (language, file) in files() {
        assert_eq!(file.faults, [], "{language}: line and fault");
        assert!(
            file.header("Plural-Forms").and_then(crate::base::i18n::plural::PluralRule::read).is_some(),
            "{language}: no rule for plurals"
        );
    }
}

#[test]
fn every_entry_has_its_wordings() {
    for (language, file) in files() {
        let plurals = file.header("Plural-Forms").and_then(crate::base::i18n::plural::PluralRule::read).unwrap().plurals();
        for entry in file.entries {
            assert!(entry.is_ready(), "{language}: no wording, or one in doubt: {}", entry.english);
            let wanted = if entry.several.is_some() { plurals } else { 1 };
            assert_eq!(entry.wordings.len(), wanted, "{language}: wordings of {}", entry.english);
        }
    }
}

#[test]
fn every_wording_keeps_the_blanks_of_its_english_one() {
    for (language, entry) in entries() {
        for text in entry.several.iter().chain(&entry.wordings) {
            assert_eq!(blanks(text), blanks(&entry.english), "{language}: {}", entry.english);
        }
    }
}

#[test]
fn every_wording_starts_and_ends_with_the_spaces_of_its_english_one() {
    for (language, entry) in entries() {
        for text in &entry.wordings {
            assert_eq!(edges(text), edges(&entry.english), "{language}: {}", entry.english);
        }
    }
}

#[test]
fn no_text_is_there_twice() {
    for (language, file) in files() {
        let mut seen = HashSet::new();
        for entry in file.entries {
            assert!(seen.insert(entry.key()), "{language}: {} is there twice", entry.english);
        }
    }
}

/// A language is read when its first text is asked for, before the window shows.
#[test]
fn a_file_is_read_in_no_time() {
    for (code, name, file) in LANGUAGES {
        let quickest = (0..5).map(|_| {
            let start = std::time::Instant::now();
            assert_eq!(Wordings::read(file).of("Save").is_some(), *code != "en");
            start.elapsed()
        });
        let quickest = quickest.min().unwrap();
        println!("{name}: read in {quickest:?}");
        assert!(quickest.as_millis() < 100, "{name}: read in {quickest:?}");
    }
}
