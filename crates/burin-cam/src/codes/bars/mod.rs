//! The bar codes.

use super::drawing::Drawing;
use super::encoder::Made;
use super::{CodeError, CodeKind, CodeOptions};

pub(super) mod check_digit;
pub(super) mod code128;
pub(super) mod code39;
mod industry;
pub(super) mod itf;
mod vehicle;

#[cfg(test)]
pub(super) use code128::PATTERNS as CODE_128_PATTERNS;

/// The most characters a bar code takes: longer, no reader sees it whole.
const MOST_CHARACTERS: usize = 80;

/// The bars, and what is written under them for people.
pub(super) fn encoded(kind: CodeKind, text: &str, options: &CodeOptions) -> Made {
    if text.chars().count() > MOST_CHARACTERS {
        return Err(CodeError::TooLong);
    }
    let (widths, readable) = match kind {
        CodeKind::Code39 | CodeKind::Logmars => code39::widths(text, options.check_digit)?,
        CodeKind::Itf => itf::coded(text, options.check_digit)?,
        CodeKind::Vin => vehicle::widths(text)?,
        CodeKind::Code128 => (code128::widths(text)?, text.to_string()),
        _ => return industry::code(kind, text, options),
    };
    Ok((Drawing::from_widths(&widths), readable))
}

/// The digits of a text, spaces and hyphens between them left out.
pub(super) fn digits(kind: CodeKind, text: &str) -> Result<Vec<u8>, CodeError> {
    let digits = text
        .chars()
        .filter(|c| !matches!(c, ' ' | '-'))
        .map(|c| c.to_digit(10).map(|d| d as u8).ok_or(CodeError::Character(kind, c)))
        .collect::<Result<Vec<u8>, CodeError>>()?;
    if digits.is_empty() {
        return Err(CodeError::Empty);
    }
    Ok(digits)
}

/// Digits as they are written.
pub(super) fn written(digits: &[u8]) -> String {
    digits.iter().map(|d| char::from(b'0' + d)).collect()
}
