//! Tests of the bar codes: read back from the outlines of their bars.

use super::super::bars::CODE_128_PATTERNS;
use super::*;

/// The widths of the bars and the gaps between them, in turn, as they are drawn.
fn widths(symbol: &Symbol) -> Vec<u8> {
    let shapes = symbol.shapes(&PLAIN).unwrap();
    let mut bars: Vec<[f64; 2]> = shapes
        .paths
        .iter()
        .map(|p| {
            let (lo, hi) = burin_geometry::geom::bbox([p]).unwrap();
            assert_eq!((p.pts.len(), lo[1], hi[1]), (4, 0.0, 20.0), "a bar is a rectangle");
            [lo[0], hi[0]]
        })
        .collect();
    bars.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let edges = bars.concat();
    edges.windows(2).map(|e| (e[1] - e[0]).round() as u8).collect()
}

/// The bars as a line of ones and zeros.
fn bits(symbol: &Symbol) -> String {
    widths(symbol).iter().enumerate().map(|(k, w)| if k % 2 == 0 { "1" } else { "0" }.repeat(*w as usize)).collect()
}

/// The widths as a text.
fn digits(widths: &[u8]) -> String {
    widths.iter().map(|w| w.to_string()).collect()
}

/// The values of a Code 128's signs, its check and stop signs seen to and left out.
fn code128_values(text: &str) -> Vec<usize> {
    let signs = CODE_128_PATTERNS;
    let all = widths(&symbol(CodeKind::Code128, text));
    let (body, stop) = all.split_at(all.len() - 7);
    assert_eq!(digits(stop), "2331112");
    let mut values: Vec<usize> =
        body.chunks(6).map(|w| signs.iter().position(|s| s.iter().map(|b| b - b'0').eq(w.iter().copied())).unwrap()).collect();
    let check = values.pop().unwrap();
    assert_eq!((values[0] + values.iter().enumerate().map(|(k, v)| k * v).sum::<usize>()) % 103, check);
    values
}

/// What a Code 128 says.
fn read_code128(text: &str) -> String {
    let values = code128_values(text);
    let mut set = values[0];
    let mut out = String::new();
    for v in &values[1..] {
        match (set, v) {
            (_, 101) | (_, 100) | (_, 99) if !(set == 105 && *v == 99) => set = 103 + (101 - v),
            (105, v) => out.push_str(&format!("{v:02}")),
            (103, v @ 64..=95) => out.push(char::from(*v as u8 - 64)),
            (_, v) => out.push(char::from(*v as u8 + 32)),
        }
    }
    out
}

#[test]
fn code_128_reads_back() {
    for text in ["A-0007", "a", "00", "0", "12345", "123456x7890", "Hello, World! ~", "\tTAB\r\n", "ab\tcd\x01", "99999999A1"] {
        assert_eq!(read_code128(text), text);
    }
}

#[test]
fn code_128_takes_the_shortest_way() {
    // Digits two by two from the start; the odd one out in the ordinary set.
    assert_eq!(code128_values("123456"), [105, 12, 34, 56]);
    assert_eq!(code128_values("A1"), [104, 33, 17]);
    assert_eq!(code128_values("A-123456"), [104, 33, 13, 99, 12, 34, 56]);
    assert_eq!(code128_values("A\t"), [103, 33, 73], "control characters are only in set A");
}

#[test]
fn code_128_signs_are_all_there() {
    let signs = CODE_128_PATTERNS;
    assert_eq!(signs.iter().collect::<std::collections::HashSet<_>>().len(), 106);
    for s in signs {
        assert_eq!(s.iter().map(|b| b - b'0').sum::<u8>(), 11);
        assert_eq!((s[0] + s[2] + s[4]) % 2, 0, "the bars of a sign add up to an even number");
    }
}

#[test]
fn code_39_comes_out_as_published() {
    // Star, A, star: the printed pattern, wide bars three times thin ones.
    let bar = |letters: &str| letters.bytes().map(|b| if b == b'w' { 3 } else { 1 }).collect::<Vec<u8>>();
    let expected = [bar("nwnnwnwnn"), vec![1], bar("wnnnnwnnw"), vec![1], bar("nwnnwnwnn")].concat();
    assert_eq!(widths(&symbol(CodeKind::Code39, "A")), expected);
    // Each character has three wide bars of nine, all different.
    let mut seen = std::collections::HashSet::new();
    for c in "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ-.$/+%".chars() {
        let sign = widths(&symbol(CodeKind::Code39, &c.to_string()))[10..19].to_vec();
        assert_eq!(sign.iter().filter(|w| **w == 3).count(), 3);
        assert!(seen.insert(sign));
    }
}

#[test]
fn code_39_adds_its_check_character() {
    let options = CodeOptions { check_digit: true, ..Default::default() };
    assert_eq!(Symbol::new(CodeKind::Code39, "CODE39", &options).unwrap().readable(), "CODE39W");
    assert_eq!(symbol(CodeKind::Code39, "CODE 39").readable(), "CODE 39");
}

#[test]
fn code_39_says_what_it_cannot_hold() {
    assert_eq!(refused(CodeKind::Code39, "a"), CodeError::Character(CodeKind::Code39, 'a'));
    assert_eq!(refused(CodeKind::Code39, "A*"), CodeError::Character(CodeKind::Code39, '*'));
}

#[test]
fn shop_numbers_get_their_check_digit() {
    for (kind, short, whole) in [
        (CodeKind::Ean13, "400638133393", "4006381333931"),
        (CodeKind::Ean13, "978-0-306-40615-7", "9780306406157"),
        (CodeKind::Ean8, "7351353", "73513537"),
        (CodeKind::UpcA, "03600029145", "036000291452"),
        (CodeKind::UpcA, "0 36000 29145 2", "036000291452"),
    ] {
        let code = symbol(kind, short);
        assert_eq!(code.readable(), whole);
        assert_eq!(bits(&code), bits(&symbol(kind, whole)));
    }
    assert_eq!(refused(CodeKind::Ean13, "4006381333932"), CodeError::CheckDigit { right: '1', found: '2' });
    assert_eq!(refused(CodeKind::Ean8, "123"), CodeError::DigitCount { kind: CodeKind::Ean8, with_check: 8, found: 3 });
    assert_eq!(refused(CodeKind::UpcA, "12345678901x"), CodeError::Character(CodeKind::UpcA, 'x'));
    assert_eq!(refused(CodeKind::Ean13, " - "), CodeError::Empty);
}

#[test]
fn shop_numbers_come_out_as_published() {
    // 4006381333931: the first digit, 4, in the odd and even sides of the next six.
    let left = ["0001101", "0100111", "0101111", "0111101", "0001001", "0110011"].concat();
    let right = ["1000010", "1000010", "1000010", "1110100", "1000010", "1100110"].concat();
    assert_eq!(bits(&symbol(CodeKind::Ean13, "4006381333931")), format!("101{left}01010{right}101"));
    // UPC-A is the EAN-13 that starts with a 0.
    assert_eq!(bits(&symbol(CodeKind::UpcA, "036000291452")), bits(&symbol(CodeKind::Ean13, "0036000291452")));
    let ean8 = ["0111011", "0111101", "0110001", "0011001"].concat();
    let right = ["1000010", "1001110", "1000010", "1000100"].concat();
    assert_eq!(bits(&symbol(CodeKind::Ean8, "73513537")), format!("101{ean8}01010{right}101"));
}

#[test]
fn itf_writes_digits_two_by_two() {
    // 3 in the bars, 8 in the gaps between them.
    assert_eq!(digits(&widths(&symbol(CodeKind::Itf, "38"))), format!("1111{}311", "3331111311"));
    assert_eq!(refused(CodeKind::Itf, "123"), CodeError::OddDigits);
    let options = CodeOptions { check_digit: true, ..Default::default() };
    // A crate's number: that of the goods in it with another digit in front.
    assert_eq!(Symbol::new(CodeKind::Itf, "1540014128876", &options).unwrap().readable(), "15400141288763");
    assert_eq!(Symbol::new(CodeKind::Itf, "1234", &options), Err(CodeError::OddDigits), "the check digit counts");
}

#[test]
fn bar_codes_say_what_they_cannot_hold() {
    assert_eq!(refused(CodeKind::Code128, "été"), CodeError::Character(CodeKind::Code128, 'é'));
    assert_eq!(refused(CodeKind::Code128, &"a".repeat(81)), CodeError::TooLong);
    assert_eq!(refused(CodeKind::Code128, ""), CodeError::Empty);
    burin_base::i18n::set_language_here(burin_base::i18n::Lang::from_code("fr").unwrap());
    assert_eq!(
        refused(CodeKind::Code128, "été").text(),
        "Le Code 128 accepte les lettres sans accents, les chiffres et les signes courants, pas «\u{a0}é\u{a0}»."
    );
    assert_eq!(refused(CodeKind::UpcA, "1").text(), "UPC-A prend 11 chiffres, ou 12 avec le chiffre de contrôle\u{a0}: ici il y en a 1.");
    assert_eq!(refused(CodeKind::Ean8, "73513530").text(), "Le dernier chiffre, qui contrôle les autres, devrait être 7, pas 0.");
    burin_base::i18n::set_language_here(burin_base::i18n::Lang::english());
}

#[test]
fn serial_numbers_fill_a_code() {
    // As Copy with variables does: the zeros kept, the check digit that of the number filled in.
    let filled = burin_base::formula::filled("40063813{a:4}", "{", "}", &|n| (n == "a").then(|| "7".to_string()));
    assert_eq!(symbol(CodeKind::Ean13, &filled).readable(), "4006381300070");
}
