//! The numbers of goods in shops: EAN-13, EAN-8, UPC-A and UPC-E, and the small codes beside them.

use super::super::bars::check_digit::{check_digit, with_check_digit};
use super::super::bars::{digits, written};
use super::super::cells::Cells;
use super::super::drawing::Drawing;
use super::super::encoder::{cells, Made};
use super::{CodeError, CodeKind};
use anyd::codes::ean::EanEncoder;

/// The gap before the small code, in modules.
const GAP: usize = 9;

/// Each digit on the left half: widths of light, dark, light, dark. On the right half the same
/// widths start dark.
const DIGITS: [[u8; 4]; 10] = [
    [3, 2, 1, 1],
    [2, 2, 2, 1],
    [2, 1, 2, 2],
    [1, 4, 1, 1],
    [1, 1, 3, 2],
    [1, 2, 3, 1],
    [1, 1, 1, 4],
    [1, 3, 1, 2],
    [1, 2, 1, 3],
    [3, 1, 1, 2],
];
/// EAN-13's first digit has no bars of its own: it is in which of the next six are written
/// backwards.
const BACKWARDS: [[bool; 6]; 10] = {
    const L: bool = false;
    const G: bool = true;
    [
        [L, L, L, L, L, L],
        [L, L, G, L, G, G],
        [L, L, G, G, L, G],
        [L, L, G, G, G, L],
        [L, G, L, L, G, G],
        [L, G, G, L, L, G],
        [L, G, G, G, L, L],
        [L, G, L, G, L, G],
        [L, G, L, G, G, L],
        [L, G, G, L, G, L],
    ]
};

/// A code for shops, and after a `+` the small one beside it.
pub(super) fn code(kind: CodeKind, text: &str) -> Made {
    match kind {
        CodeKind::Ean2 | CodeKind::Ean5 => {
            let (small, readable) = small(kind, text)?;
            return Ok((Drawing::bars(small), readable));
        }
        CodeKind::UpcE => return upc_e(text),
        _ => {}
    }
    let parts = if kind == CodeKind::Ean8 { None } else { text.split_once('+') };
    let (number, beside) = parts.map_or((text, None), |(number, beside)| (number, Some(beside)));
    let all = digits(kind, number)?;
    let all = with_check_digit(kind, all, if kind == CodeKind::Ean8 { 8 } else { 12 + usize::from(kind != CodeKind::UpcA) })?;
    number_beside(kind, &all, beside)
}

/// The code of these digits, the check digit among them, with the small one beside it.
pub(super) fn number_beside(kind: CodeKind, all: &[u8], beside: Option<&str>) -> Made {
    let bars = match all.len() {
        8 => halves(&all[..4], BACKWARDS[0], &all[4..]),
        12 => halves(&all[..6], BACKWARDS[0], &all[6..]),
        13 => halves(&all[1..7], BACKWARDS[all[0] as usize], &all[7..]),
        found => return Err(CodeError::DigitCount { kind, with_check: 13, found }),
    };
    let (mut cells, mut readable) = (Cells::from_widths(&bars), written(all));
    if let Some(beside) = beside {
        let kind = if digits(kind, beside)?.len() == 2 { CodeKind::Ean2 } else { CodeKind::Ean5 };
        let (small, text) = small(kind, beside)?;
        cells = cells.beside(GAP, &small);
        readable = format!("{readable} {text}");
    }
    Ok((Drawing::bars(cells), readable))
}

/// The small code of 2 or 5 digits.
fn small(kind: CodeKind, text: &str) -> Result<(Cells, String), CodeError> {
    let text = written(&digits(kind, text)?);
    let encoder = EanEncoder::new();
    let built = if kind == CodeKind::Ean2 { encoder.build_ean2(&text) } else { encoder.build_ean5(&text) };
    Ok((cells(kind, &encoder, built)?, text))
}

/// UPC-E: the 12 digits of a UPC-A with four or five zeros left out, as 6 digits between the
/// first (0 or 1) and the check digit.
fn upc_e(text: &str) -> Made {
    let kind = CodeKind::UpcE;
    let mut all = digits(kind, text)?;
    if all.len() == 6 {
        all.insert(0, 0);
    }
    if !matches!(all.len(), 7 | 8) || all[0] > 1 {
        return Err(CodeError::Form(kind));
    }
    let [n, a, b, c, d, e, f] = [0, 1, 2, 3, 4, 5, 6].map(|k| all[k]);
    let whole = match f {
        0..=2 => [n, a, b, f, 0, 0, 0, 0, c, d, e],
        3 => [n, a, b, c, 0, 0, 0, 0, 0, d, e],
        4 => [n, a, b, c, d, 0, 0, 0, 0, 0, e],
        _ => [n, a, b, c, d, e, 0, 0, 0, 0, f],
    };
    let right = check_digit(&whole);
    if let Some(found) = all.get(7).filter(|found| **found != right) {
        let shown = |d: u8| char::from(b'0' + d);
        return Err(CodeError::CheckDigit { right: shown(right), found: shown(*found) });
    }
    all.truncate(7);
    all.push(right);
    let readable = written(&all);
    let encoder = EanEncoder::new();
    let built = encoder.build_upce(&readable);
    Ok((Drawing::bars(cells(kind, &encoder, built)?), readable))
}

/// The bars of the left half and the right half, with the guards at both ends and between them.
fn halves(left: &[u8], backwards: [bool; 6], right: &[u8]) -> Vec<u8> {
    let mut widths = vec![1, 1, 1];
    for (d, back) in left.iter().zip(backwards) {
        let mut digit = DIGITS[*d as usize];
        if back {
            digit.reverse();
        }
        widths.extend(digit);
    }
    widths.extend([1; 5]);
    widths.extend(right.iter().flat_map(|d| DIGITS[*d as usize]));
    widths.extend([1; 3]);
    widths
}
