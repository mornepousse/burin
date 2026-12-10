//! The codes made of squares: QR codes and Data Matrix.

use super::cells::Cells;
use super::{CodeError, CodeOptions, Correction};
use datamatrix::{DataMatrix, SymbolList};
use qrcodegen::{QrCode, QrCodeEcc, QrSegment, Version};

/// A QR code, of the smallest version that holds the text. Digits alone, or capitals and digits,
/// take less room; the rest is written in UTF-8.
pub(super) fn qr(text: &str, options: &CodeOptions) -> Result<Cells, CodeError> {
    let correction = match options.correction {
        Correction::Low => QrCodeEcc::Low,
        Correction::Medium => QrCodeEcc::Medium,
        Correction::Quartile => QrCodeEcc::Quartile,
        Correction::High => QrCodeEcc::High,
    };
    // Far longer than the largest code holds: not worth reading.
    if text.len() > 10_000 {
        return Err(CodeError::TooLong);
    }
    let largest = Version::new(options.largest_version.clamp(1, CodeOptions::LARGEST_VERSION));
    let code = QrCode::encode_segments_advanced(&QrSegment::make_segments(text), correction, Version::new(1), largest, None, true)
        .map_err(|_| CodeError::TooLong)?;
    let size = code.size() as usize;
    Ok(Cells::new(size, size, |x, y| code.get_module(x as i32, y as i32)))
}

/// A square Data Matrix, the smallest that holds the text.
pub(super) fn data_matrix(text: &str) -> Result<Cells, CodeError> {
    let code = DataMatrix::encode_str(text, SymbolList::default().enforce_square()).map_err(|_| CodeError::TooLong)?;
    let bitmap = code.bitmap();
    let (columns, rows) = (bitmap.width(), bitmap.height());
    let mut dark = vec![false; columns * rows];
    for (x, y) in bitmap.pixels() {
        dark[y * columns + x] = true;
    }
    Ok(Cells::new(columns, rows, |x, y| dark[y * columns + x]))
}
