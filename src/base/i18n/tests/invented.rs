//! A language nobody speaks, to show that its file and its line are all that a language takes.

use super::*;
use crate::base::i18n::lang::Language;
use crate::{tf, tn};

/// The file: texts of the program with a wording, and a language with three plurals.
const FILE: &str = r#"
msgid ""
msgstr ""
"Language: zz\n"
"Plural-Forms: nplurals=3; plural=(n == 1 ? 0 : n % 10 >= 2 && n % 10 <= 4 ? 1 : 2);\n"

msgid "Save"
msgstr "Vasi"

#, fuzzy
msgid "Open"
msgstr "Napo"

msgid "Moved {a} to {b}"
msgstr "{b} <- {a}"

msgid "{} shape in {name}"
msgid_plural "{} shapes in {name}"
msgstr[0] "{name}: {} pesha"
msgstr[1] "{name}: {} peshi"
msgstr[2] "{name}: {} peshu"
"#;

/// The line, as list.rs has it.
const LINE: (&str, &str, &str) = ("zz", "Zzlang", FILE);

#[test]
fn a_language_is_a_file_and_a_line() {
    let language = Lang::of(Box::leak(Box::new(Language::new(LINE.0, LINE.1, LINE.2))));
    set_language_here(language);
    assert_eq!(crate::base::i18n::language().name(), "Zzlang");
    assert_eq!(tr("Save"), "Vasi");
    assert_eq!(tr("Open"), "Open", "a wording in doubt isn't used");
    assert_eq!(tr("Cancel"), "Cancel", "no wording: English");
    let (a, b) = (1, 2);
    assert_eq!(tf!("Moved {a} to {b}"), "2 <- 1");
    let name = "a.svg";
    let shapes = |n: usize| tn!(n, "{} shape in {name}", "{} shapes in {name}", n);
    assert_eq!([1, 3, 5, 21, 22].map(shapes), ["1 pesha", "3 peshi", "5 peshu", "21 peshu", "22 peshi"].map(|s| format!("a.svg: {s}")));
    set_language_here(Lang::english());
    assert_eq!([0, 1, 2].map(shapes), ["0 shapes in a.svg", "1 shape in a.svg", "2 shapes in a.svg"]);
}

#[test]
fn every_line_of_the_list_is_a_language_one_can_choose() {
    assert_eq!(Lang::english().code(), "en");
    for lang in Lang::all() {
        assert_eq!(Lang::from_code(lang.code()), Some(lang));
        assert!(!lang.name().is_empty() && !lang.dictionaries().is_empty());
    }
}
