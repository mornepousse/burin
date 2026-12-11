//! Tests of the kinds of codes as a list to choose from, and of all of them at once.

use super::published::published;
use super::*;
use crate::geometry::geom::bbox;

#[test]
fn every_kind_says_what_it_is_for() {
    crate::base::i18n::set_language_here(crate::base::i18n::Lang::from_code("fr").unwrap());
    let mut names = std::collections::HashSet::new();
    for kind in CodeKind::ALL {
        assert!(names.insert(kind.name()), "{kind:?}: two of this name");
        for text in [kind.used_for(), kind.accepts()] {
            assert!(text.ends_with('.') && text.chars().count() < 130, "{kind:?}: {text}");
        }
        assert_eq!(kind.is_bars(), kind.usual_height() > 0.0, "{kind:?}");
    }
    crate::base::i18n::set_language_here(crate::base::i18n::Lang::english());
}

#[test]
fn every_kind_has_a_text_to_show() {
    for kind in CodeKind::ALL {
        assert!(Symbol::new(kind, kind.sample(), &CodeOptions::default()).is_ok(), "{kind:?}");
    }
}

/// With something still to fill in, there is a code to see and place all the same.
#[test]
fn a_text_to_fill_in_shows_a_code() {
    for kind in CodeKind::ALL {
        for text in ["##number##", "{a:12}"] {
            let code = Code::new(kind, text, 40.0);
            assert!(code.has_marks() && code.shapes().is_ok(), "{kind:?} {text}");
        }
    }
    assert!(Code::new(CodeKind::Ean13, "##", 40.0).shapes().is_err());
}

#[test]
fn the_kinds_of_a_family_follow_one_another() {
    let mut families: Vec<CodeFamily> = CodeKind::ALL.iter().map(|k| k.family()).collect();
    families.dedup();
    let in_use: Vec<CodeFamily> = CodeFamily::ALL.into_iter().filter(|f| families.contains(f)).collect();
    assert_eq!(families, in_use);
}

/// Whatever is typed, a code comes out or a reason why not.
#[test]
fn no_text_stops_the_program() {
    let hostile = [
        "",
        " ",
        "0",
        "00",
        "é",
        "木",
        "\u{1F600}",
        "\0",
        "\x7f",
        "\u{80}",
        "\u{ff}",
        "a\nb",
        "+",
        "-",
        "()",
        "(01)",
        "(01",
        "(10)\u{e9}",
        "(99)x",
        "(00)",
        "ABCD",
        "A1B",
        "4294967296",
        "99999999999999999999999999",
        "-1",
        "1e9",
        "1.5",
        "1+2",
        "123456789012+",
        "+12",
        "𝟙𝟚𝟛",
        "٣٤٥",
        "\u{FEFF}1",
        "M",
        "X",
        "979",
        "(8110)",
        "{a}",
        "%%%",
        "\\",
        "\"",
        "a\tb",
        "\u{1d}",
        "\r\n",
    ];
    let mut texts: Vec<String> = hostile.iter().map(|t| t.to_string()).collect();
    for one in ["0", "9", "a", "A", "%", "\0", "\u{ff}", "木", "1a", "A1"] {
        texts.extend([2, 3, 5, 7, 8, 11, 12, 13, 14, 17, 18, 20, 26, 31, 49, 80, 93, 94, 300, 2000, 9000].map(|n| one.repeat(n)));
    }
    texts.extend((1..40).map(|n| "12345678901234567890"[..].repeat(2)[..n].to_string()));
    for kind in CodeKind::ALL {
        for text in &texts {
            for (correction, check_digit) in [(Correction::Low, false), (Correction::High, true)] {
                let options = CodeOptions { correction, check_digit, largest_version: 0, smallest_columns: 0 };
                match Symbol::new(kind, text, &options) {
                    Ok(code) => assert!(code.columns() > 0 && !code.readable().is_empty(), "{kind:?} {text:?}"),
                    Err(why) => assert!(!why.text().is_empty()),
                }
            }
        }
    }
}

#[test]
fn every_kind_stays_in_its_size() {
    for p in published() {
        let code = Symbol::new(p.kind, p.text, &p.options).unwrap();
        for look in [PLAIN, QUIET, INVERTED, CodeLook { quiet_zone: false, ..INVERTED }, CodeLook { size: CodeSize::Width(40.0), ..QUIET }]
        {
            let shapes = code.shapes(&look).unwrap();
            let (lo, hi) = bbox(&shapes.paths).unwrap();
            let inside = lo.iter().all(|v| *v >= -1e-9) && hi[0] <= shapes.width + 1e-9 && hi[1] <= shapes.height + 1e-9;
            assert!(inside, "{:?}: {lo:?} {hi:?}", p.kind);
            assert!(shapes.narrowest > 0.0 && shapes.narrowest <= shapes.module, "{:?}", p.kind);
            if let CodeSize::Width(width) = look.size {
                assert!((shapes.width - width).abs() < 1e-9);
            }
            // A tool that goes through, and one that doesn't.
            let module = code.module_for_tool(1.0, &look);
            let at = |module: f64| code.shapes(&CodeLook { size: CodeSize::Module(module), ..look }).unwrap();
            assert!(at(module * 1.01).lets_through(1.0) && !at(module * 0.99).lets_through(1.0), "{:?}", p.kind);
        }
    }
}
