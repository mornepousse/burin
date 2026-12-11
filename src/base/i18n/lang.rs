//! A language the interface can be in.

use super::list::LANGUAGES;
use super::wordings::Wordings;
use std::sync::{LazyLock, OnceLock};

/// Every language, in the order of the list.
static ALL: LazyLock<Vec<Language>> =
    LazyLock::new(|| LANGUAGES.iter().map(|(code, name, file)| Language::new(code, name, file)).collect());

/// A language the interface can be in: one of those in list.rs.
#[derive(Clone, Copy)]
pub struct Lang(&'static Language);

/// What a language is made of.
pub(super) struct Language {
    code: &'static str,
    name: &'static str,
    /// Its file of wordings; empty for English, the language the code is written in.
    file: &'static str,
    /// The file once read, which the first text asked for in this language does.
    wordings: OnceLock<Wordings>,
}

impl Language {
    pub(super) fn new(code: &'static str, name: &'static str, file: &'static str) -> Language {
        Language { code, name, file, wordings: OnceLock::new() }
    }
}

impl Lang {
    /// The language the code is written in.
    pub fn english() -> Lang {
        Lang(&ALL[0])
    }

    /// Every language the program can be in.
    pub fn all() -> impl Iterator<Item = Lang> {
        ALL.iter().map(Lang)
    }

    /// A language that isn't in the list.
    #[cfg(test)]
    pub(super) fn of(language: &'static Language) -> Lang {
        Lang(language)
    }

    /// The language by its own name, whichever one the program is in.
    pub fn name(self) -> &'static str {
        self.0.name
    }

    /// The short name it's kept under in files: "en", "fr".
    pub fn code(self) -> &'static str {
        self.0.code
    }

    pub fn from_code(code: &str) -> Option<Lang> {
        Lang::all().find(|l| l.code() == code)
    }

    /// The language for the name a computer gives to its own, such as `fr_FR.UTF-8` or `fr-CA`.
    pub(super) fn from_computer(name: &str) -> Option<Lang> {
        let name = name.split(['.', '@']).next().unwrap_or_default().replace('-', "_");
        let alone = name.split('_').next().unwrap_or_default();
        Lang::from_code(&name).or_else(|| Lang::from_code(alone))
    }

    /// How the spelling dictionaries for it are named, the one to prefer first.
    pub fn dictionaries(self) -> Vec<String> {
        if self == Lang::english() {
            return ["en_US", "en_GB", "en"].map(String::from).into();
        }
        vec![format!("{}_{}", self.code(), self.code().to_uppercase()), self.code().to_string()]
    }

    pub(super) fn wordings(self) -> &'static Wordings {
        self.0.wordings.get_or_init(|| Wordings::read(self.0.file))
    }
}

impl PartialEq for Lang {
    fn eq(&self, other: &Lang) -> bool {
        self.code() == other.code()
    }
}

impl Eq for Lang {}

impl std::fmt::Debug for Lang {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(self.name())
    }
}
