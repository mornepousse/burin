//! The HIBC codes of hospital supplies: a `+`, the text and a character that checks it, in one of
//! the ordinary codes.

use super::super::bars::{code128, code39};
use super::super::drawing::Drawing;
use super::super::encoder::Made;
use super::super::squares;
use super::{CodeError, CodeKind, CodeOptions};

/// What it holds, each counting as its place in the sum that checks the others.
const CHARACTERS: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ-. $/+%";
/// The longest the standard lets it be, and the longest that is still read as bars.
const LONGEST: usize = 110;
const MOST_IN_BARS: usize = 80;

pub(super) fn code(kind: CodeKind, text: &str, options: &CodeOptions) -> Made {
    let text = checked(kind, text)?;
    if kind.is_bars() && text.len() > MOST_IN_BARS {
        return Err(CodeError::TooLong);
    }
    let drawing = match kind {
        CodeKind::Hibc128 => Drawing::from_widths(&code128::widths(&text)?),
        CodeKind::HibcDataMatrix => squares::data_matrix(&text, options)?,
        CodeKind::HibcQr => squares::qr(&text, options)?,
        _ => Drawing::from_widths(&code39::widths(&text, false)?.0),
    };
    Ok((drawing, format!("*{text}*")))
}

/// The text after its `+`, with the character that checks it.
fn checked(kind: CodeKind, text: &str) -> Result<String, CodeError> {
    let text = text.trim().to_ascii_uppercase();
    let mut all = if text.starts_with('+') { text } else { format!("+{text}") };
    if all.len() > LONGEST + 1 {
        return Err(CodeError::TooLong);
    }
    if !all[1..].starts_with(|c: char| c.is_ascii_uppercase()) {
        return Err(CodeError::Form(kind));
    }
    let places: Option<Vec<usize>> = all.chars().map(|c| CHARACTERS.find(c)).collect();
    let sum: usize = places.ok_or(CodeError::Form(kind))?.iter().sum();
    all.push(char::from(CHARACTERS.as_bytes()[sum % CHARACTERS.len()]));
    Ok(all)
}
