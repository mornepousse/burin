//! A vehicle's number (VIN), as a Code 39.

use super::{code39, CodeError, CodeKind};

/// How much each of its 17 characters counts for in the sum that checks them (ISO 3779, as
/// North America has it): the ninth is the check itself.
const WEIGHTS: [u32; 17] = [8, 7, 6, 5, 4, 3, 2, 10, 0, 9, 8, 7, 6, 5, 4, 3, 2];
/// What each letter counts as, from A on; 0 for I, O and Q, which a number never has.
const LETTERS: [u32; 26] = [1, 2, 3, 4, 5, 6, 7, 8, 0, 1, 2, 3, 4, 5, 0, 7, 0, 9, 2, 3, 4, 5, 6, 7, 8, 9];

pub(super) fn widths(text: &str) -> Result<(Vec<u8>, String), CodeError> {
    let number: String = text.trim().to_ascii_uppercase();
    let values: Option<Vec<u32>> = number.chars().map(value).collect();
    let values = values.filter(|v| v.len() == WEIGHTS.len()).ok_or(CodeError::Form(CodeKind::Vin))?;
    // Only those of North America must agree with their ninth character.
    if matches!(number.as_bytes()[0], b'1'..=b'5') {
        let sum: u32 = values.iter().zip(WEIGHTS).map(|(v, w)| v * w).sum();
        let right = char::from_digit(sum % 11, 10).unwrap_or('X');
        let found = char::from(number.as_bytes()[8]);
        if found != right {
            return Err(CodeError::VehicleCheck { right, found });
        }
    }
    code39::widths(&number, false)
}

/// What a character counts as; `None` when a vehicle's number can't have it.
fn value(c: char) -> Option<u32> {
    match c {
        '0'..='9' => c.to_digit(10),
        'A'..='Z' => Some(LETTERS[c as usize - 'A' as usize]).filter(|v| *v > 0),
        _ => None,
    }
}
