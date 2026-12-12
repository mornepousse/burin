//! MaxiCode, with any text in it (mode 4).

use super::super::encoder::cells;
use super::{western, CodeError, CodeKind, Drawing};
use anyd::codes::maxicode::MaxiCodeEncoder;

pub(super) fn code(text: &str) -> Result<Drawing, CodeError> {
    let encoder = MaxiCodeEncoder::new();
    let built = encoder.build(&western(CodeKind::MaxiCode, text)?);
    cells(CodeKind::MaxiCode, &encoder, built).map(Drawing::Hexagons)
}
