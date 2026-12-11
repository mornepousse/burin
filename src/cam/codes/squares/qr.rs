//! QR codes.

use super::super::cells::Cells;
use super::super::{CodeOptions, Correction};
use super::{CodeError, Drawing};
use qrcodegen::{BitBuffer, DataTooLong, QrCode, QrCodeEcc, QrSegment, QrSegmentMode, Version};
use std::ops::RangeInclusive;

/// The marks of data for goods and of bytes.
const GOODS: u32 = 0b0101;
const BYTES: u32 = 0b0100;
/// More bits than any version holds.
const MOST_BITS: usize = 24_000;

/// A QR code, of the smallest version that holds the text. Digits alone, or capitals and digits,
/// take less room; the rest is written in UTF-8.
pub(in crate::cam::codes) fn code(text: &str, options: &CodeOptions) -> Result<Drawing, CodeError> {
    let versions = versions(options);
    let (smallest, largest) = (Version::new(*versions.start()), Version::new(*versions.end()));
    let segments = QrSegment::make_segments(text);
    let code =
        QrCode::encode_segments_advanced(&segments, correction(options), smallest, largest, None, true).map_err(|_| CodeError::TooLong)?;
    Ok(drawing(&code))
}

/// A QR code of data for goods: the mark that says so (FNC1 in first place), then the bytes.
pub(in crate::cam::codes) fn goods(data: &[u8], options: &CodeOptions) -> Result<Drawing, CodeError> {
    let wanted = correction(options);
    for version in versions(options).map(Version::new) {
        let counter = if version.value() < 10 { 8 } else { 16 };
        let mut bits = BitBuffer(Vec::new());
        bits.append_bits(GOODS, 4);
        bits.append_bits(BYTES, 4);
        let count = u32::try_from(data.len()).map_err(|_| CodeError::TooLong)?;
        if count >> counter != 0 {
            continue;
        }
        bits.append_bits(count, counter);
        data.iter().for_each(|b| bits.append_bits(u32::from(*b), 8));
        let fits = |ecl: &QrCodeEcc| *ecl >= wanted && bits.0.len() <= capacity(version, *ecl);
        // The most correction that fits in this version.
        if let Some(ecl) = [QrCodeEcc::High, QrCodeEcc::Quartile, QrCodeEcc::Medium, QrCodeEcc::Low].into_iter().find(fits) {
            let codewords = filled_up(bits.0, capacity(version, ecl));
            return Ok(drawing(&QrCode::encode_codewords(version, ecl, &codewords, None)));
        }
    }
    Err(CodeError::TooLong)
}

/// The versions to choose from: each is four squares wider than the one before, the first 21.
fn versions(options: &CodeOptions) -> RangeInclusive<u8> {
    let largest = options.largest_version.clamp(1, CodeOptions::LARGEST_VERSION);
    let smallest = options.smallest_columns.saturating_sub(17).div_ceil(4).clamp(1, usize::from(largest));
    smallest as u8..=largest
}

/// How many bits a version holds, which the crate only says when there are too many.
fn capacity(version: Version, ecl: QrCodeEcc) -> usize {
    let too_long = QrSegment::new(QrSegmentMode::Numeric, 1, vec![false; MOST_BITS]);
    match QrCode::encode_segments_advanced(&[too_long], ecl, version, version, None, false) {
        Err(DataTooLong::DataOverCapacity(_, most)) => most,
        _ => 0,
    }
}

/// The bits as bytes, with four zeros to end them if they fit, then the filling of the standard.
fn filled_up(mut bits: Vec<bool>, capacity: usize) -> Vec<u8> {
    bits.resize((bits.len() + 4).min(capacity).next_multiple_of(8), false);
    let mut bytes: Vec<u8> = bits.chunks(8).map(|b| b.iter().fold(0, |byte, bit| byte << 1 | u8::from(*bit))).collect();
    let missing = (capacity / 8).saturating_sub(bytes.len());
    bytes.extend([0xEC, 0x11].into_iter().cycle().take(missing));
    bytes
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
