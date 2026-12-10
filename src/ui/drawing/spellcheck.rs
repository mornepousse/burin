//! The spelling of a text being set: its wrong words under it, each with what may have been meant.

use crate::i18n::{language, tr, Lang};
use crate::spelling::{self, Speller};
use crate::ui::app::App;
use crate::ui::theme;
use egui::{RichText, Ui};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

/// The settings file that keeps the spelling choices.
const SPELLING_FILE: &str = "spelling.json";

/// How many wrong words are listed.
const WRONG_WORDS_SHOWN: usize = 4;

/// What is kept about the spelling.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Kept {
    #[serde(default)]
    pub off: bool,
    /// The dictionary chosen; none, the one for the program's language.
    #[serde(default)]
    pub dictionary: Option<PathBuf>,
    /// Words said to be right.
    #[serde(default)]
    pub own: Vec<String>,
}

/// The spelling of the text being set.
#[derive(Default)]
pub(crate) struct Spelling {
    pub kept: Kept,
    /// The dictionaries of this computer, once looked for.
    found: Option<Vec<(String, PathBuf)>>,
    /// The dictionary in use, and the file it comes from.
    pub book: Option<(PathBuf, Result<Speller, String>)>,
    /// What was proposed for the words already looked up.
    looked_up: HashMap<String, Option<Vec<String>>>,
}

impl Spelling {
    /// The dictionaries there are, looked for the first time they're asked for. None in tests.
    fn dictionaries(&mut self) -> &[(String, PathBuf)] {
        if self.found.is_none() {
            if let Some(kept) = crate::ui::settings::read_json(SPELLING_FILE) {
                self.kept = kept;
            }
        }
        self.found.get_or_insert_with(|| if cfg!(test) { Vec::new() } else { spelling::installed() })
    }

    /// Has the dictionary to use at hand.
    fn get_ready(&mut self) {
        self.dictionaries();
        let fits = self.found.as_deref().and_then(|f| fitting(f, language()));
        let Some(wanted) = self.kept.dictionary.clone().or(fits) else { return };
        if self.book.as_ref().is_none_or(|(p, _)| *p != wanted) {
            self.book = Some((wanted.clone(), Speller::open(&wanted)));
            self.looked_up.clear();
        }
    }

    fn keep(&self) {
        crate::ui::settings::write_json(SPELLING_FILE, &self.kept);
    }

    /// The wrong words of a text, where each is, and what may have been meant.
    fn wrong(&mut self, text: &str) -> Vec<(usize, String, Vec<String>)> {
        let Some((_, Ok(book))) = &self.book else { return Vec::new() };
        let mut out: Vec<(usize, String, Vec<String>)> = Vec::new();
        for (at, word) in spelling::words(text) {
            if out.len() >= WRONG_WORDS_SHOWN {
                break;
            }
            let own = self.kept.own.iter().any(|o| o.to_lowercase() == word.to_lowercase());
            if own || out.iter().any(|(_, w, _)| w == word) {
                continue;
            }
            if self.looked_up.len() > 500 {
                self.looked_up.clear();
            }
            let meant = self.looked_up.entry(word.to_string()).or_insert_with(|| (!book.knows(word)).then(|| book.proposals(word)));
            if let Some(meant) = meant {
                out.push((at, word.to_string(), meant.clone()));
            }
        }
        out
    }
}

impl App {
    /// The wrong words of a text in its form, put right by a click.
    pub(super) fn check_spelling(&mut self, ui: &mut Ui, text: &mut String) {
        // A browser has no dictionary files, and checks nothing drawn in a canvas.
        if crate::platform::WEB {
            return;
        }
        let spelling = &mut self.spelling;
        spelling.get_ready();
        let mut on = !spelling.kept.off;
        ui.horizontal(|ui| {
            if ui.checkbox(&mut on, tr("Spelling")).changed() {
                spelling.kept.off = !on;
                spelling.keep();
            }
            if on {
                Self::dictionary_choice(spelling, ui);
            }
        });
        if !on {
            return;
        }
        match &spelling.book {
            Some((_, Err(why))) => {
                ui.add(egui::Label::new(RichText::new(why).size(11.5).color(theme::ERROR)).wrap());
            }
            None => {
                let said = tr("There is no dictionary on this computer. You can choose one: a .dic file, with its .aff file beside it.");
                ui.add(egui::Label::new(RichText::new(said).size(11.5).color(theme::MUTED())).wrap());
            }
            _ => {}
        }
        for (at, word, meant) in spelling.wrong(text) {
            ui.push_id(("wrong word", at), |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.label(RichText::new(&word).color(theme::ERROR).underline());
                    for m in &meant {
                        let button = ui.small_button(m).on_hover_text(tf!("Write {} instead", m));
                        if button.clicked() && text.get(at..at + word.len()) == Some(word.as_str()) {
                            text.replace_range(at..at + word.len(), m);
                        }
                    }
                    let keep = ui.small_button(tr("It is right")).on_hover_text(tr("Keeps this word: it won't be marked again."));
                    if keep.clicked() {
                        spelling.kept.own.push(word.clone());
                        spelling.keep();
                    }
                });
            });
        }
    }

    /// Which dictionary checks the spelling.
    fn dictionary_choice(spelling: &mut Spelling, ui: &mut Ui) {
        let name = |p: &std::path::Path| p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let shown = spelling.book.as_ref().map_or_else(|| tr("None").to_string(), |(p, _)| name(p));
        let found = spelling.dictionaries().to_vec();
        egui::ComboBox::from_id_salt("dictionary").width(90.0).selected_text(shown).show_ui(ui, |ui| {
            let mut chosen = None;
            for (n, path) in &found {
                let on = spelling.book.as_ref().is_some_and(|(p, _)| p == path);
                if ui.selectable_label(on, n).clicked() {
                    chosen = Some(path.clone());
                }
            }
            if ui.button(tr("Choose a dictionary...")).clicked() {
                chosen = crate::platform::FileDialog::new().add_filter(tr("Dictionary"), &["dic"]).pick_file();
            }
            if chosen.is_some() {
                spelling.kept.dictionary = chosen;
                spelling.keep();
                ui.close();
            }
        });
    }
}

/// The dictionary for a language among those there are: the commonest country's first.
fn fitting(found: &[(String, PathBuf)], language: Lang) -> Option<PathBuf> {
    let wanted: &[&str] = match language {
        Lang::French => &["fr_FR", "fr"],
        Lang::English => &["en_US", "en_GB", "en"],
    };
    wanted.iter().find_map(|w| found.iter().find(|(n, _)| n.starts_with(w))).map(|(_, p)| p.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dictionary_is_the_one_of_the_language() {
        let found: Vec<(String, PathBuf)> =
            ["de_DE", "en_GB", "en_US", "fr-moderne", "fr_FR"].map(|n| (n.to_string(), PathBuf::from(n))).into();
        assert_eq!(fitting(&found, Lang::French), Some("fr_FR".into()));
        assert_eq!(fitting(&found, Lang::English), Some("en_US".into()));
        assert_eq!(fitting(&found[..1], Lang::French), None);
    }
}
