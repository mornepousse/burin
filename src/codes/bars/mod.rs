//! The bar codes.

use super::drawing::Drawing;
use super::{CodeError, CodeKind, CodeOptions};

mod check_digit;
mod code128;
mod code39;
mod ean;
mod itf;

#[cfg(test)]
pub(super) use code128::PATTERNS as CODE_128_PATTERNS;

/// The most characters a bar code takes: longer, no reader sees it whole.
const MOST_CHARACTERS: usize = 80;

/// The bars, and what is written under them for people.
pub(super) fn encoded(kind: CodeKind, text: &str, options: &CodeOptions) -> Result<(Drawing, String), CodeError> {
    if text.chars().count() > MOST_CHARACTERS {
        return Err(CodeError::TooLong);
    }
    let (widths, readable) = match kind {
        CodeKind::Code39 => code39::widths(text, options.check_digit)?,
        CodeKind::Itf => itf::widths(text, options.check_digit)?,
        CodeKind::Ean13 => ean::ean13(text)?,
        CodeKind::Ean8 => ean::ean8(text)?,
        CodeKind::UpcA => ean::upc_a(text)?,
        _ => (code128::widths(text)?, text.to_string()),
    };
    Ok((Drawing::from_widths(&widths), readable))
}

/// The digits of a text, spaces and hyphens between them left out.
fn digits(kind: CodeKind, text: &str) -> Result<Vec<u8>, CodeError> {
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
fn written(digits: &[u8]) -> String {
    digits.iter().map(|d| char::from(b'0' + d)).collect()
}
