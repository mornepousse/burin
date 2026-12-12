//! Aztec codes and runes.

use super::super::encoder::cells;
use super::{western, CodeError, CodeKind, Drawing};
use anyd::codes::aztec::AztecEncoder;
use anyd::Segment;

/// The smallest that holds the text, compact or full.
pub(super) fn code(text: &str) -> Result<Drawing, CodeError> {
    let encoder = AztecEncoder::new();
    let built = encoder.build(vec![Segment::byte(western(CodeKind::Aztec, text)?)]);
    cells(CodeKind::Aztec, &encoder, built).map(Drawing::squares)
}

pub(super) fn rune(text: &str) -> Result<Drawing, CodeError> {
    let number: u32 = text.trim().parse().map_err(|_| CodeError::Form(CodeKind::AztecRune))?;
    let number = u8::try_from(number).map_err(|_| CodeError::Range { kind: CodeKind::AztecRune, least: 0, most: 255 })?;
    let encoder = AztecEncoder::new();
    let built = Ok(encoder.build_rune(number));
    cells(CodeKind::AztecRune, &encoder, built).map(Drawing::squares)
}
