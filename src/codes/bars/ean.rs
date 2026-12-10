//! The numbers of goods in shops: EAN-13, EAN-8 and UPC-A.

use super::check_digit::with_check_digit;
use super::{digits, written, CodeError, CodeKind};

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

pub(super) fn ean13(text: &str) -> Result<(Vec<u8>, String), CodeError> {
    let all = with_check_digit(CodeKind::Ean13, digits(CodeKind::Ean13, text)?, 13)?;
    Ok((halves(&all[1..7], BACKWARDS[all[0] as usize], &all[7..]), written(&all)))
}

pub(super) fn ean8(text: &str) -> Result<(Vec<u8>, String), CodeError> {
    let all = with_check_digit(CodeKind::Ean8, digits(CodeKind::Ean8, text)?, 8)?;
    Ok((halves(&all[..4], BACKWARDS[0], &all[4..]), written(&all)))
}

pub(super) fn upc_a(text: &str) -> Result<(Vec<u8>, String), CodeError> {
    let all = with_check_digit(CodeKind::UpcA, digits(CodeKind::UpcA, text)?, 12)?;
    Ok((halves(&all[..6], BACKWARDS[0], &all[6..]), written(&all)))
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
