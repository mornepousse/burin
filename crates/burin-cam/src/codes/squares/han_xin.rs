//! Han Xin.

use super::super::encoder::cells;
use super::super::{CodeOptions, Correction};
use super::{CodeError, CodeKind, Drawing};
use anyd::codes::hanxin::{EcLevel, HanXinEncoder};

pub(super) fn code(text: &str, options: &CodeOptions) -> Result<Drawing, CodeError> {
    if !text.is_ascii() {
        return Err(CodeError::Form(CodeKind::HanXin));
    }
    let level = match options.correction {
        Correction::Low => EcLevel::L1,
        Correction::Medium => EcLevel::L2,
        Correction::Quartile => EcLevel::L3,
        Correction::High => EcLevel::L4,
    };
    let encoder = HanXinEncoder::new();
    let built = encoder.build_text(text, level);
    cells(CodeKind::HanXin, &encoder, built).map(Drawing::squares)
}
