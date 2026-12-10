//! QR codes.

use super::super::cells::Cells;
use super::super::{CodeOptions, Correction};
use super::{CodeError, Drawing};
use qrcodegen::{QrCode, QrCodeEcc, QrSegment, Version};

/// A QR code, of the smallest version that holds the text. Digits alone, or capitals and digits,
/// take less room; the rest is written in UTF-8.
pub(super) fn code(text: &str, options: &CodeOptions) -> Result<Drawing, CodeError> {
    let largest = Version::new(options.largest_version.clamp(1, CodeOptions::LARGEST_VERSION));
    let segments = QrSegment::make_segments(text);
    let code = QrCode::encode_segments_advanced(&segments, correction(options), Version::new(1), largest, None, true)
        .map_err(|_| CodeError::TooLong)?;
    Ok(drawing(&code))
}

fn correction(options: &CodeOptions) -> QrCodeEcc {
    match options.correction {
        Correction::Low => QrCodeEcc::Low,
        Correction::Medium => QrCodeEcc::Medium,
        Correction::Quartile => QrCodeEcc::Quartile,
        Correction::High => QrCodeEcc::High,
    }
}

fn drawing(code: &QrCode) -> Drawing {
    let size = code.size() as usize;
    Drawing::squares(Cells::new(size, size, |x, y| code.get_module(x as i32, y as i32)))
}
