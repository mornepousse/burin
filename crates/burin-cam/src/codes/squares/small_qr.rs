//! Micro QR and rectangular QR codes.

use super::super::encoder::cells;
use super::super::{CodeOptions, Correction};
use super::{CodeError, CodeKind, Drawing};
use anyd::codes::microqr::{MicroEcLevel, MicroQrEncoder};
use anyd::codes::rmqr::{RmqrEcLevel, RmqrEncoder};

pub(super) fn micro(text: &str, options: &CodeOptions) -> Result<Drawing, CodeError> {
    let level = match options.correction {
        Correction::Low => MicroEcLevel::L,
        Correction::Medium => MicroEcLevel::M,
        Correction::Quartile | Correction::High => MicroEcLevel::Q,
    };
    let encoder = MicroQrEncoder::new();
    let built = encoder.build_text(text, level);
    cells(CodeKind::MicroQr, &encoder, built).map(Drawing::squares)
}

pub(super) fn rectangular(text: &str, options: &CodeOptions) -> Result<Drawing, CodeError> {
    let level = match options.correction {
        Correction::Low | Correction::Medium => RmqrEcLevel::M,
        Correction::Quartile | Correction::High => RmqrEcLevel::H,
    };
    let encoder = RmqrEncoder::new();
    let built = encoder.build_text(text, level);
    cells(CodeKind::RectQr, &encoder, built).map(Drawing::squares)
}
