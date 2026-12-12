//! DotCode.

use super::super::encoder::cells;
use super::{CodeError, CodeKind, Drawing};
use anyd::codes::dotcode::DotCodeEncoder;

pub(super) fn code(text: &str) -> Result<Drawing, CodeError> {
    if !text.is_ascii() {
        return Err(CodeError::Form(CodeKind::DotCode));
    }
    let encoder = DotCodeEncoder::new();
    let built = encoder.build_bytes(text.as_bytes());
    cells(CodeKind::DotCode, &encoder, built).map(Drawing::Dots)
}
