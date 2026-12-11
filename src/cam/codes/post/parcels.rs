//! The numbers of parcels.

use super::super::bars::{code128, digits, itf, written};
use super::super::drawing::Drawing;
use super::super::encoder::Made;
use super::{CodeError, CodeKind};

/// How much each digit of an international number counts for in the sum that checks them (UPU S10).
const WEIGHTS: [u32; 8] = [8, 6, 4, 2, 3, 5, 9, 7];

/// Germany's: digits, the last of which checks the others, as an ITF.
pub(super) fn german(kind: CodeKind, text: &str, with_check: usize) -> Made {
    let mut all: Vec<u8> = digits(kind, &text.replace('.', ""))?;
    let given = (all.len() == with_check).then(|| all.pop()).flatten();
    if all.len() + 1 != with_check {
        return Err(CodeError::DigitCount { kind, with_check, found: all.len() });
    }
    // From the last, four times and nine times in turn.
    let sum: u32 = all.iter().rev().enumerate().map(|(k, d)| u32::from(*d) * if k % 2 == 0 { 4 } else { 9 }).sum();
    let right = ((10 - sum % 10) % 10) as u8;
    see_to(right, given)?;
    all.push(right);
    Ok((Drawing::from_widths(&itf::widths(&all)), written(&all)))
}

/// Between countries: two letters for the service, eight digits and the one that checks them, two
/// letters for the country.
pub(super) fn international(text: &str) -> Made {
    let text: String = text.chars().filter(|c| *c != ' ').collect();
    let wrong = || CodeError::Form(CodeKind::ParcelNumber);
    let letters = |t: &str| t.bytes().all(|b| b.is_ascii_uppercase());
    if !text.is_ascii() || !matches!(text.len(), 12 | 13) {
        return Err(wrong());
    }
    let (service, rest) = text.split_at(2);
    let (number, country) = rest.split_at(rest.len() - 2);
    if !letters(service) || !letters(country) || !number.bytes().all(|b| b.is_ascii_digit()) {
        return Err(wrong());
    }
    let number: Vec<u8> = number.bytes().map(|b| b - b'0').collect();
    let sum: u32 = number.iter().zip(WEIGHTS).map(|(d, w)| u32::from(*d) * w).sum();
    let right = match 11 - sum % 11 {
        10 => 0,
        11 => 5,
        digit => digit as u8,
    };
    see_to(right, number.get(8).copied())?;
    let all = format!("{service}{}{right}{country}", written(&number[..8]));
    Ok((Drawing::from_widths(&code128::widths(&all)?), all))
}

/// Sees that the digit that checks the others, when it is there, is right.
fn see_to(right: u8, given: Option<u8>) -> Result<(), CodeError> {
    let shown = |d: u8| char::from(b'0' + d);
    match given.filter(|found| *found != right) {
        Some(found) => Err(CodeError::CheckDigit { right: shown(right), found: shown(found) }),
        None => Ok(()),
    }
}
