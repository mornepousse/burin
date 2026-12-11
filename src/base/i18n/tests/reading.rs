//! Reading a language's file, in order or not.

use crate::base::i18n::plural::PluralRule;
use crate::base::i18n::po;
use crate::base::i18n::wordings::{in_context, Wordings};

#[test]
fn a_text_over_several_lines_is_one() {
    let w = Wordings::read("msgid \"\"\n\"One\\n\"\n\"two \\\"three\\\"\"\nmsgstr \"\"\n\"Un\\n\"\n\"deux\"\n");
    assert_eq!(w.of("One\ntwo \"three\""), Some("Un\ndeux"));
}

#[test]
fn a_word_with_two_meanings_has_a_wording_for_each() {
    let w = Wordings::read("msgid \"Cut\"\nmsgstr \"Couper\"\n\nmsgctxt \"noun\"\nmsgid \"Cut\"\nmsgstr \"Coupe\"\n");
    assert_eq!([w.of("Cut"), w.of(&in_context("noun", "Cut"))], [Some("Couper"), Some("Coupe")]);
}

#[test]
fn what_cant_be_read_leaves_the_rest_alone() {
    let bad = [
        "msgid \"Bad\nmsgstr \"x\"",
        "msgid \"Bad\"\nmsgsrt \"x\"",
        "msgid \"Bad\"",
        "msgid \"Bad\"\nmsgstr \"x\" y",
        "msgid \"Bad\"\nmsgstr[99999999999] \"x\"",
        "msgid \"Bad\"\nmsgid \"Bad\"\nmsgstr \"\"",
        "rubbish",
        "\"rubbish\"",
        "msgid Bad\\",
        "#, fuzzy\n#| msgid \"Older\"\nmsgid \"Bad\"\nmsgstr \"x\"",
        "#~ msgid \"Bad\"\n#~ msgstr \"x\"",
    ];
    for bad in bad {
        let w = Wordings::read(&format!("msgid \"One\"\nmsgstr \"Un\"\n\n{bad}\n\nmsgid \"Two\"\nmsgstr \"Deux\"\n"));
        assert_eq!([w.of("One"), w.of("Bad"), w.of("Two")], [Some("Un"), None, Some("Deux")], "{bad}");
    }
}

#[test]
fn a_file_cut_short_anywhere_is_read_as_far_as_it_goes() {
    let file = "\u{feff}msgid \"\"\r\nmsgstr \"Plural-Forms: nplurals=2; plural=(n > 1);\\n\"\r\n\r\nmsgid \"é{}\"\r\nmsgid_plural \"é{}s\"\r\nmsgstr[0] \"à\"\r\nmsgstr[1] \"ç\"\r\n";
    for (end, _) in file.char_indices() {
        Wordings::read(&file[..end]);
    }
    assert!(po::read(file).faults.is_empty());
    assert_eq!([0, 1, 2].map(|n| Wordings::read(file).counted("é{}", n).map(String::from)), ["à", "à", "ç"].map(|s| Some(s.to_string())));
}

#[test]
fn the_plurals_follow_the_language_s_rule() {
    let forms = |rule: &str, numbers: [u64; 6]| numbers.map(|n| PluralRule::read(rule).unwrap().form(n));
    assert_eq!(forms("nplurals=2; plural=(n > 1);", [0, 1, 2, 5, 21, 100]), [0, 0, 1, 1, 1, 1]);
    assert_eq!(forms("nplurals=2; plural=n != 1", [0, 1, 2, 5, 21, 100]), [1, 0, 1, 1, 1, 1]);
    assert_eq!(forms("nplurals=1; plural=0;", [0, 1, 2, 5, 21, 100]), [0; 6]);
    let slavic = "nplurals=3; plural=(n%10==1 && n%100!=11 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2);";
    assert_eq!(forms(slavic, [1, 2, 5, 11, 21, 112]), [0, 1, 2, 2, 0, 2]);
    // A rule that gives more than there are, or divides by nothing.
    assert_eq!(forms("nplurals=2; plural=n;", [0, 1, 2, 5, 21, u64::MAX]), [0, 1, 1, 1, 1, 1]);
    assert_eq!(forms("nplurals=2; plural=n % 0 + n / 0;", [0, 1, 2, 5, 21, 100]), [0; 6]);
}

#[test]
fn a_rule_that_makes_no_sense_is_refused() {
    let deep = format!("nplurals=2; plural={}n", "(".repeat(5000));
    let not = format!("nplurals=2; plural={}n", "!".repeat(200_000));
    for rule in
        ["", "nplurals=0; plural=0", "nplurals=2", "nplurals=2; plural=", "nplurals=2; plural=n >", "nplurals=2; plural=n ? 1", &deep, &not]
    {
        assert!(PluralRule::read(rule).is_none(), "{}", rule.get(..40).unwrap_or(rule));
    }
}
