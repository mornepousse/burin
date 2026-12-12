//! Tests of the single-line fonts.

use super::super::{letter_carets, text_paths};
use super::*;
use crate::geom::{bbox, SAME};

/// A French sentence with every letter of the alphabet and many accents.
const PANGRAM: &str = "Voix ambiguë d'un cœur qui au zéphyr préfère les jattes de kiwis";

/// What else a French text is written with.
const OTHERS: &str = "0123456789.,;:!?()-+=/&%@#\"'*«»°€’–…àâçêîïôùûüÿæÀÂÇÉÈÊËÎÏÔÙÛŒÆ²×";

fn style(font: &SingleLineFont, bold: bool, italic: bool) -> TextStyle {
    TextStyle { font: font.name.into(), bold, italic, ..Default::default() }
}

/// Every way to write with every font: upright, bold, italic, both.
fn every_style() -> impl Iterator<Item = (&'static SingleLineFont, bool, bool)> {
    SINGLE_LINE.iter().flat_map(|f| [(false, false), (true, false), (false, true), (true, true)].map(|(b, i)| (f, b, i)))
}

#[test]
fn every_font_has_all_a_french_text_needs() {
    for (font, bold, italic) in every_style() {
        let (letters, _) = font.strokes(bold, italic);
        let alphabet = ('a'..='z').chain('A'..='Z');
        for ch in PANGRAM.chars().chain(OTHERS.chars()).chain(alphabet) {
            let Some(letter) = letters.own(ch) else { panic!("{} lacks {ch}", font.name) };
            assert!(letter.width() > 0.0, "{}: {ch} takes no room", font.name);
            if ch == ' ' {
                continue;
            }
            assert!(!letter.strokes().is_empty(), "{}: {ch} is empty", font.name);
            for p in letter.strokes().iter().flatten() {
                assert!(p[0].is_finite() && p[1].is_finite(), "{}: {ch}", font.name);
            }
        }
    }
}

#[test]
fn a_capital_is_as_tall_as_asked_in_every_font() {
    for (font, bold, italic) in every_style() {
        let top = |text: &str| bbox(&text_paths(text, 10.0, [0.0, 0.0], &style(font, bold, italic))).unwrap().1[1];
        assert!((top("H") - 10.0).abs() < 0.05, "{}: {}", font.name, top("H"));
        for ch in ["E", "M", "O", "A"] {
            assert!((top(ch) - 10.0).abs() < 2.5, "{}: {ch} is {} tall", font.name, top(ch));
        }
        assert!(top("x") < 10.5, "{}", font.name);
    }
}

/// The accents go over their letters: higher than the letter, near its middle, and above nothing else.
#[test]
fn an_accent_stands_over_its_letter() {
    for font in SINGLE_LINE {
        let (letters, _) = font.strokes(false, false);
        for (plain, accented) in [('e', 'é'), ('e', 'è'), ('a', 'à'), ('u', 'û'), ('E', 'É'), ('i', 'ï')] {
            let wide = |ch: char| bbox(&paths_of(letters, ch)).unwrap();
            let ((lo, hi), (lo2, hi2)) = (wide(plain), wide(accented));
            let k = letters.capital();
            assert!(plain == 'i' || hi2[1] > hi[1] + 0.05 * k, "{}: {accented} is no taller than {plain}", font.name);
            assert!(hi2[1] < hi[1] + 0.8 * k, "{}: {accented} is too tall", font.name);
            assert!(lo2[0] > lo[0] - 0.3 * k && hi2[0] < hi[0] + 0.35 * k, "{}: {accented} reaches beside {plain}", font.name);
        }
    }
}

fn paths_of(letters: &StrokeFont, ch: char) -> Vec<Path> {
    letters.own(ch).unwrap().strokes().iter().map(|s| Path::open(s.clone())).collect()
}

/// The two fonts there were first, which saved projects use, keep every plain letter as it was.
#[test]
fn the_first_two_fonts_are_as_they_were() {
    let files = [
        ("Single Line Sans", false, include_str!("../../../../../assets/fonts/futural.jhf")),
        ("Single Line Sans", true, include_str!("../../../../../assets/fonts/futuram.jhf")),
        ("Single Line Script", false, include_str!("../../../../../assets/fonts/scripts.jhf")),
        ("Single Line Script", true, include_str!("../../../../../assets/fonts/scripts.jhf")),
    ];
    for (name, bold, file) in files {
        let style = TextStyle { font: name.into(), bold, ..Default::default() };
        // A letter on its own, its height chosen so that one of the file's units is one long.
        let values =
            |line: &'static str| line.as_bytes()[8..].as_chunks::<2>().0.iter().map(|c| [f64::from(c[0]) - 82.0, 82.0 - f64::from(c[1])]);
        let h: Vec<f64> = values(file.lines().nth(40).unwrap()).skip(1).filter(|p| p[0] != -50.0).map(|p| p[1]).collect();
        let (base, top) = h.iter().fold((f64::MAX, f64::MIN), |(lo, hi), y| (lo.min(*y), hi.max(*y)));
        for (ch, line) in (' '..='~').zip(file.lines()) {
            let edges = values(line).next().unwrap();
            let (left, right) = (edges[0], -edges[1]);
            let drawn: Vec<P> = values(line).skip(1).filter(|p| *p != [-50.0, 0.0]).map(|p| [p[0] - left, p[1] - base]).collect();
            let paths = text_paths(&ch.to_string(), top - base, [0.0, 0.0], &style);
            let now: Vec<P> = paths.iter().flat_map(|p| p.pts.iter().copied()).collect();
            assert_eq!(now, drawn, "{name}: {ch}");
            assert_eq!(letter_carets(&ch.to_string(), top - base, [0.0, 0.0], &style)[0].advance, right - left, "{name}: {ch}");
        }
    }
}

#[test]
fn a_letter_no_font_has_is_a_question_mark_and_a_greek_one_is_borrowed() {
    let style = style(&SINGLE_LINE[0], false, false);
    let drawn = |text: &str| text_paths(text, 1.0, [0.0, 0.0], &style);
    assert_eq!(drawn("\u{4e00}"), drawn("?"));
    assert_ne!(drawn("Ω"), drawn("?"));
    let top = bbox(&drawn("Ω")).unwrap().1[1];
    assert!((top - 1.0).abs() < 0.1, "as tall as the font's own: {top}");
}

#[test]
fn bold_and_italic_use_the_fonts_own_when_it_has_them() {
    let roman = single_line_font("Single Line Roman").unwrap();
    let drawn = |bold, italic| text_paths("a", 1.0, [0.0, 0.0], &style(roman, bold, italic));
    let all = [drawn(false, false), drawn(true, false), drawn(false, true), drawn(true, true)];
    for (i, a) in all.iter().enumerate() {
        assert!(all[..i].iter().all(|b| a != b), "four different drawings");
    }
    // A font with no bold stays as it is.
    let script = single_line_font("Single Line Script").unwrap();
    assert!(!script.has_bold());
    let drawn = |bold| text_paths("a", 1.0, [0.0, 0.0], &style(script, bold, false));
    assert_eq!(drawn(true), drawn(false));
}

/// The letters of a joined hand meet the next: each ends near where its neighbour starts.
#[test]
fn the_letters_of_a_script_join() {
    for name in ["Script", "Cursive", "Double Script", "Allure", "Capitol", "Decorous Script", "Pepita"] {
        let (letters, _) = single_line_font(&format!("Single Line {name}")).unwrap().strokes(false, false);
        for ch in ['a', 'i', 'n', 'u', 'é'] {
            let right = bbox(&paths_of(letters, ch)).unwrap().1[0];
            let gap = letters.own(ch).unwrap().right() - right;
            assert!(gap < 0.12 * letters.capital(), "{name}: {ch} stops {gap} short of the next letter");
        }
    }
}

#[test]
fn the_gothic_german_s_is_round_at_the_end_of_a_word() {
    let font = single_line_font("Single Line Gothic German").unwrap();
    let letters = font.strokes(false, false).0;
    let long = stroke_font::LONG_S.to_string();
    for (line, wanted) in [("les", "les"), ("soins", "Loins"), ("des, Es", "des, Es"), ("sss s", "LLs s")] {
        assert_eq!(String::from_iter(letters.as_written(line)), wanted.replace('L', &long), "{line}");
    }
    let drawn = |text: &str| text_paths(text, 1.0, [0.0, 0.0], &style(font, false, false));
    assert_ne!(drawn("s"), drawn(&long));
    let plain = single_line_font("Single Line NewStroke").unwrap().strokes(false, false).0;
    assert_eq!(String::from_iter(plain.as_written("soins")), "soins");
}

#[test]
fn curves_are_followed_in_fine_steps() {
    // A quarter of a circle of radius 1000, nearly: no step strays more than asked.
    let k = 1000.0 * 0.552_284_75;
    let mut pts = vec![[1000.0, 0.0]];
    curves::along_curve([[1000.0, 0.0], [1000.0, k], [k, 1000.0], [0.0, 1000.0]], 0.5, &mut pts);
    for w in pts.windows(2) {
        let middle = ((w[0][0] + w[1][0]) / 2.0).hypot((w[0][1] + w[1][1]) / 2.0);
        assert!((middle - 1000.0).abs() < 0.8, "{middle}");
    }
    // A corner stays a corner, a straight line straight, and the points are kept.
    let bent = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]];
    assert_eq!(curves::smoothed(&bent, 0.01), bent);
    let soft = [[0.0, 0.0], [5.0, 1.0], [10.0, 4.0]];
    let smooth = curves::smoothed(&soft, 0.01);
    assert!(smooth.len() > 3 && soft.iter().all(|p| smooth.iter().any(|q| (p[0] - q[0]).abs() < SAME && (p[1] - q[1]).abs() < SAME)));
}
