//! The texts the code asks for, and those the languages have.

use super::source::{closing, sources, Source, Token};
use super::*;
use crate::i18n::list::LANGUAGES;
use crate::i18n::po;
use crate::i18n::wordings::in_context;
use std::collections::HashSet;

/// A text the code asks for, and where.
struct Asked {
    text: String,
    path: String,
}

/// Functions that look up the wording of the text they are given: the folder or file, the function.
const THAT_TRANSLATE: &[(&str, &str)] = &[("ui/menus/", "entry"), ("ui/menus/", "later"), ("ui/model/livehelp.rs", "say")];

/// Tables and functions whose texts are looked up when they are shown: the file, and the name.
/// Those of their texts that start with a small letter are names kept in files, and aren't shown;
/// those in capitals only are kinds of files, the same in every language.
const TABLES: &[(&str, &str)] = &[
    ("burin-cam/codes/catalogue.rs", "kind_info"),
    ("burin-geometry/clipart.rs", "CLIPART"),
    ("burin-project/job.rs", "MATERIALS"),
    ("burin-project/job.rs", "RESOLUTIONS"),
    ("ui/app_state/carve.rs", "name"),
    ("ui/drawing/fontpick.rs", "weight_name"),
    ("ui/help.rs", "PAGES"),
    ("ui/job_setup/stock_picture.rs", "height_zero_spots"),
    ("ui/keys/action.rs", "ACTIONS"),
    ("ui/keys/action.rs", "SECTIONS"),
    ("ui/menus/edit.rs", "align_menu"),
    ("ui/menus/file.rs", "file_exchange_items"),
    ("ui/menus/help.rs", "help_menu"),
    ("ui/menus/toolpaths.rs", "toolpath_kind_items"),
    ("ui/menus/view.rs", "view_tiling_items"),
    ("ui/model/viewcube.rs", "CUBE_SIDES"),
    ("ui/toolpaths/merge.rs", "merge_window"),
];

/// Folders whose every text is shown, looked up where it is shown: the models of things to make,
/// whose names, settings, pieces and problems are written as data. As in the tables, a text that
/// starts with a small letter is a key, and one in capitals only is the same in every language.
const SHOWN_FOLDERS: &[&str] = &["burin-geometry/makers/"];

/// The files that look up texts written somewhere else, with in how many places. The texts are in
/// the tables above, or their own file has a test for them.
const FROM_TABLES: &[(&str, usize)] = &[
    ("burin-cam/machine_models.rs", 1),
    ("burin-cam/codes/code_kind.rs", 3),
    ("burin-project/pictures/board_picture.rs", 1),
    ("burin-project/series/maker_pieces.rs", 2),
    ("ui/clipart.rs", 1),
    ("ui/drawing/fontpick.rs", 1),
    ("ui/drawing/makers/mod.rs", 9),
    ("ui/drawing/makers/place.rs", 1),
    ("ui/drawing/makers/settings_form.rs", 4),
    ("ui/drawing/makers/tiles.rs", 5),
    ("ui/help.rs", 2),
    ("ui/job_setup/mod.rs", 3),
    ("ui/job_setup/stock_picture.rs", 2),
    ("ui/keys/action.rs", 1),
    ("ui/menus/edit.rs", 2),
    ("ui/menus/file.rs", 1),
    ("ui/menus/help.rs", 1),
    ("ui/menus/mod.rs", 4),
    ("ui/menus/toolpaths.rs", 1),
    ("ui/menus/view.rs", 1),
    ("ui/model/boardpicture.rs", 1),
    ("ui/model/livehelp.rs", 1),
    ("ui/model/viewcube.rs", 1),
    ("ui/preferences.rs", 1),
    ("ui/toolpaths/merge.rs", 1),
    ("ui/toolpaths/preview_panel.rs", 1),
    ("ui/toolpaths/profile_forms.rs", 1),
];

/// The texts between two places of a file.
fn texts(tokens: &[Token]) -> impl Iterator<Item = &String> {
    tokens.iter().filter_map(|t| match t {
        Token::Text(text) => Some(text),
        _ => None,
    })
}

/// Whether the tokens at a place read `word` then `signs`.
fn reads(tokens: &[Token], at: usize, word: &str, signs: &str) -> bool {
    matches!(&tokens[at], Token::Word(w) if w == word)
        && signs.chars().enumerate().all(|(k, sign)| tokens.get(at + 1 + k) == Some(&Token::Sign(sign)))
        && !(at > 0 && tokens[at - 1] == Token::Word("fn".into()))
}

/// The texts a file asks the wording of, and the places where it asks for one that isn't written there.
fn asked_in(source: &Source) -> (Vec<String>, usize) {
    let (mut found, mut elsewhere) = (Vec::new(), 0);
    let tokens = &source.tokens;
    for at in 0..tokens.len() {
        let called = |open: usize| &tokens[open..closing(tokens, open)];
        if reads(tokens, at, "tr", "(") {
            let before = found.len();
            found.extend(texts(called(at + 1)).cloned());
            elsewhere += usize::from(found.len() == before);
        } else if reads(tokens, at, "tf", "!(") || reads(tokens, at, "tn", "!(") {
            found.extend(texts(called(at + 2)).next().cloned());
        } else if reads(tokens, at, "tr_in", "(") {
            let both: Vec<&String> = texts(called(at + 1)).collect();
            found.push(in_context(both[0], both[1]));
        } else if THAT_TRANSLATE.iter().any(|(path, name)| source.path.starts_with(path) && reads(tokens, at, name, "(")) {
            let text = texts(called(at + 1)).next();
            elsewhere += usize::from(text.is_none());
            found.extend(text.cloned());
        }
    }
    (found, elsewhere)
}

/// The texts of a table, or of a function.
fn in_table(source: &Source, name: &str) -> Vec<String> {
    let tokens = &source.tokens;
    let is = |t: Option<&Token>, words: &[&str]| matches!(t, Some(Token::Word(w)) if words.contains(&w.as_str()));
    let start = (1..tokens.len())
        .find(|i| is(tokens.get(*i), &[name]) && is(tokens.get(i - 1), &["const", "static", "fn"]))
        .unwrap_or_else(|| panic!("{}: no {name}", source.path));
    let mut at = start;
    // To the end of the table, or of the function's braces.
    while at < tokens.len() && tokens[at] != Token::Sign(';') {
        let braces = tokens[at] == Token::Sign('{');
        at = if matches!(tokens[at], Token::Sign('(' | '[' | '{')) { closing(tokens, at) } else { at + 1 };
        if braces {
            break;
        }
    }
    texts(&tokens[start..at]).filter(|t| is_shown(t)).cloned().collect()
}

/// Whether a text of a table is shown: not a key in small letters, nor a kind of file in capitals.
fn is_shown(text: &str) -> bool {
    !text.starts_with(char::is_lowercase) && text.contains(char::is_lowercase)
}

/// Every text the program asks the wording of.
fn every_text() -> Vec<Asked> {
    let sources = sources();
    let mut asked = Vec::new();
    for source in &sources {
        asked.extend(asked_in(source).0.into_iter().map(|text| Asked { text, path: source.path.clone() }));
    }
    for (path, name) in TABLES {
        let source = sources.iter().find(|s| s.path == *path).unwrap_or_else(|| panic!("no file {path}"));
        let found = in_table(source, name);
        assert!(!found.is_empty(), "{path}: no text in {name}");
        asked.extend(found.into_iter().map(|text| Asked { text, path: path.to_string() }));
    }
    for folder in SHOWN_FOLDERS {
        let inside: Vec<&Source> = sources.iter().filter(|s| s.path.starts_with(folder)).collect();
        let before = asked.len();
        for source in inside {
            asked.extend(texts(&source.tokens).filter(|t| is_shown(t)).map(|text| Asked { text: text.clone(), path: source.path.clone() }));
        }
        assert!(asked.len() > before, "{folder}: no text");
    }
    asked
}

#[test]
fn every_text_has_its_wording_in_every_language() {
    let mut missing: Vec<String> = Vec::new();
    for asked in every_text() {
        for language in missing_in(&asked.text) {
            missing.push(format!("{}, in {}: {:?}", asked.path, language, asked.text));
        }
    }
    missing.dedup();
    assert!(missing.is_empty(), "{} texts have no wording:\n{}", missing.len(), missing.join("\n"));
}

/// A text that isn't written where it's asked for can't be checked from there: its table must be
/// one the test above knows.
#[test]
fn every_text_asked_for_is_one_the_tests_know() {
    let found: Vec<(String, usize)> = sources().iter().map(|s| (s.path.clone(), asked_in(s).1)).filter(|(_, places)| *places > 0).collect();
    let known: Vec<(String, usize)> = FROM_TABLES.iter().map(|(path, places)| (path.to_string(), *places)).collect();
    let difference: Vec<_> = found.iter().filter(|f| !known.contains(f)).chain(known.iter().filter(|k| !found.contains(k))).collect();
    assert!(difference.is_empty(), "texts looked up from somewhere else: add their table to TABLES, and the file here: {difference:?}");
}

#[test]
fn no_language_has_a_wording_for_a_text_that_is_gone() {
    let sources = sources();
    let mut said: HashSet<String> = sources.iter().flat_map(|s| texts(&s.tokens)).cloned().collect();
    said.extend(every_text().into_iter().map(|asked| asked.text));
    let mut unused = Vec::new();
    for (_, name, file) in LANGUAGES {
        for entry in po::read(file).entries {
            if !said.contains(&entry.key()) || entry.several.as_ref().is_some_and(|s| !said.contains(s)) {
                unused.push(format!("{name}: {:?}", entry.english));
            }
        }
    }
    assert!(unused.is_empty(), "{} wordings of texts that are nowhere:\n{}", unused.len(), unused.join("\n"));
}

/// A text with a plural is asked for with it everywhere, so that its wording goes with the number.
#[test]
fn texts_that_change_with_a_number_are_the_same_in_the_code_and_the_files() {
    let mut counted = HashSet::new();
    for source in sources() {
        for at in 0..source.tokens.len() {
            if reads(&source.tokens, at, "tn", "!(") {
                let call = &source.tokens[at + 2..closing(&source.tokens, at + 2)];
                let both: Vec<&String> = texts(call).take(2).collect();
                counted.insert((both[0].clone(), both[1].clone()));
            }
        }
    }
    for (_, name, file) in LANGUAGES.iter().filter(|(code, ..)| *code != "en") {
        let here: HashSet<(String, String)> = po::read(file).entries.into_iter().filter_map(|e| Some((e.english, e.several?))).collect();
        let odd: Vec<_> = here.symmetric_difference(&counted).collect();
        assert!(odd.is_empty(), "{name}: {odd:?}");
    }
}
