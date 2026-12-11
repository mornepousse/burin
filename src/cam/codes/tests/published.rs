//! Every kind of code against what another program makes of the same text.
//!
//! The files of `fixtures` hold a code by line: its kind, what is asked of it, its text, where the
//! pattern comes from and the pattern. `zint` is the generator of that name; `zxing` is a pattern
//! of ours that the reader of that name has read, where there is more than one right way to write
//! the text. (A wide bar of Code 39 is three thin ones here and two there: its patterns from `zint`
//! are widened.)

use super::*;

const FIXTURES: [&str; 4] = [
    include_str!("fixtures/squares.txt"),
    include_str!("fixtures/shops.txt"),
    include_str!("fixtures/industry.txt"),
    include_str!("fixtures/post.txt"),
];

pub(super) struct Published {
    pub(super) kind: CodeKind,
    pub(super) options: CodeOptions,
    pub(super) text: &'static str,
    pattern: &'static str,
}

pub(super) fn published() -> Vec<Published> {
    let lines = FIXTURES.iter().flat_map(|f| f.lines()).filter(|l| !l.starts_with('#'));
    lines
        .map(|line| {
            let parts: Vec<&str> = line.split('|').collect();
            let kind = CodeKind::ALL.into_iter().find(|k| format!("{k:?}") == parts[0]).unwrap_or_else(|| panic!("{}", parts[0]));
            let plain = CodeOptions::default();
            let with = |correction| CodeOptions { correction, ..plain };
            let options = match parts[1] {
                "L" => with(Correction::Low),
                "M" => with(Correction::Medium),
                "Q" => with(Correction::Quartile),
                "H" => with(Correction::High),
                "check" => CodeOptions { check_digit: true, ..plain },
                _ => plain,
            };
            Published { kind, options, text: parts[2], pattern: parts[4] }
        })
        .collect()
}

/// A row of squares in hexadecimal, without the light ones at its end.
fn hexadecimal(row: &[bool]) -> String {
    let end = row.iter().rposition(|d| *d).map_or(0, |k| k + 1);
    row[..end]
        .chunks(4)
        .map(|four| char::from_digit((0..4).fold(0, |n, k| n * 2 + u32::from(four.get(k) == Some(&true))), 16).unwrap())
        .collect()
}

#[test]
fn codes_are_those_of_another_generator() {
    let mut wrong = Vec::new();
    for p in published() {
        let code = Symbol::new(p.kind, p.text, &p.options).unwrap_or_else(|e| panic!("{:?} {}: {}", p.kind, p.text, e.text()));
        let cells = code.drawing.cells();
        let row = |r: usize| hexadecimal(&(0..cells.columns()).map(|c| cells.is_dark(c, r)).collect::<Vec<bool>>());
        let pattern = (0..cells.rows()).map(row).collect::<Vec<String>>().join("/");
        if pattern != p.pattern {
            wrong.push(format!("{:?} {}\n  ours {pattern}\n  wanted {}", p.kind, p.text, p.pattern));
        }
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

/// A kind that nothing outside has checked isn't offered: it would be metal wasted.
#[test]
fn every_kind_is_checked_against_another_program() {
    let published = published();
    // Read back by a QR code reader in the tests of the squares.
    for kind in CodeKind::ALL.into_iter().filter(|k| *k != CodeKind::Qr) {
        let checked = published.iter().filter(|p| p.kind == kind).count();
        assert!(checked >= 2, "{kind:?}: {checked}");
    }
}
