//! The digit that checks the others.

use super::{CodeError, CodeKind};

/// The check digit of these: counted from the last, every other one three times.
pub(in crate::cam::codes) fn check_digit(digits: &[u8]) -> u8 {
    let sum: u32 = digits.iter().rev().enumerate().map(|(k, d)| *d as u32 * if k % 2 == 0 { 3 } else { 1 }).sum();
    ((10 - sum % 10) % 10) as u8
}

/// The digits with their check digit: added when it is left out, checked when it is there.
pub(in crate::cam::codes) fn with_check_digit(kind: CodeKind, digits: Vec<u8>, with_check: usize) -> Result<Vec<u8>, CodeError> {
    if digits.len() == with_check {
        let (found, right) = (digits[with_check - 1], check_digit(&digits[..with_check - 1]));
        if found != right {
            let shown = |d: u8| char::from(b'0' + d);
            return Err(CodeError::CheckDigit { right: shown(right), found: shown(found) });
        }
        return Ok(digits);
    }
    if digits.len() + 1 != with_check {
        return Err(CodeError::DigitCount { kind, with_check, found: digits.len() });
    }
    let check = check_digit(&digits);
    Ok(digits.into_iter().chain([check]).collect())
}
