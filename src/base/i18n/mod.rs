//! The interface's languages. The code is written with the English wording, and the other languages
//! are looked up from it, so anything that has no wording (G-code, words in project files) can't
//! change by accident. Each language's wordings are in its file, in lang/ at the root of the project.

mod computer;
mod current;
mod lang;
mod list;
mod plural;
mod po;
mod template;
mod wordings;

#[cfg(test)]
mod tests;

pub use current::{language, of_this_computer, set_language, set_language_here};
pub use lang::Lang;

/// Like `format!`, in the current language.
#[macro_export]
macro_rules! tf {
    ($template:literal $($rest:tt)*) => {
        $crate::base::i18n::fill($template, format!($template $($rest)*))
    };
}

/// Like `tf!`, for a text that changes with a number of things: first that number, then the English
/// text for one thing and for several, with the same blanks in both.
#[macro_export]
macro_rules! tn {
    ($number:expr, $one:literal, $several:literal $($rest:tt)*) => {
        match $number as u64 {
            1 => $crate::base::i18n::fill_counted(1, $one, $one, format!($one $($rest)*)),
            number => $crate::base::i18n::fill_counted(number, $one, $several, format!($several $($rest)*)),
        }
    };
}

/// A fixed text in the current language.
pub fn tr(english: &'static str) -> &'static str {
    language().wordings().of(english).unwrap_or(english)
}

/// As `tr`, for an English word that another language says in different ways: the context tells which
/// one is meant ("tool" for the drill in the hand, when "Drill" is also the toolpath).
pub fn tr_in(context: &'static str, english: &'static str) -> &'static str {
    language().wordings().of(&wordings::in_context(context, english)).unwrap_or_else(|| tr(english))
}

/// Puts what was filled into an English `format!` text into the current language's wording of it.
pub fn fill(template: &'static str, formatted: String) -> String {
    match language().wordings().of(template) {
        Some(wording) => template::refill(template, wording, formatted),
        None => formatted,
    }
}

/// As `fill`, with the wording for a number of things. The wordings are looked up from the English
/// for `one`; `template` is the English text that was filled.
pub fn fill_counted(number: u64, one: &'static str, template: &'static str, formatted: String) -> String {
    match language().wordings().counted(one, number) {
        Some(wording) => template::refill(template, wording, formatted),
        None => formatted,
    }
}

/// The names of the languages that have no wording for an English text: none, if all is well.
pub fn missing_in(english: &str) -> Vec<&'static str> {
    Lang::all().filter(|l| *l != Lang::english() && l.wordings().of(english).is_none()).map(Lang::name).collect()
}
