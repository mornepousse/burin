//! PDF417 and MicroPDF417: rows of small bars.

use super::super::drawing::Drawing;
use super::super::encoder::cells;
use super::super::{CodeOptions, Correction};
use super::{CodeError, CodeKind};
use anyd::codes::pdf417::{EcLevel, MicroPdf417Encoder, Pdf417Encoder};
use anyd::Segment;

/// The number that says a text is in UTF-8.
const UTF_8: u32 = 26;
/// How many times the crate repeats each row, which is how many modules tall it is.
const ROW: usize = 3;
const MICRO_ROW: usize = 2;

pub(super) fn full(text: &str, options: &CodeOptions) -> Result<Drawing, CodeError> {
    let level = EcLevel::new(level(text, options.correction)).ok_or(CodeError::Form(CodeKind::Pdf417))?;
    let encoder = Pdf417Encoder::new();
    let built = encoder.build(segments(text), level);
    let cells = cells(CodeKind::Pdf417, &encoder, built)?;
    Ok(Drawing::even_rows(cells.every_row(ROW), ROW as f64))
}

pub(super) fn micro(text: &str) -> Result<Drawing, CodeError> {
    let encoder = MicroPdf417Encoder::new();
    let built = encoder.build(segments(text));
    let cells = cells(CodeKind::MicroPdf417, &encoder, built)?;
    Ok(Drawing::even_rows(cells.every_row(MICRO_ROW), MICRO_ROW as f64))
}

/// How much is added to check the rest: what the standard recommends for a text this long, or
/// one level less, one or two more.
fn level(text: &str, correction: Correction) -> u8 {
    let recommended = match text.len() {
        0..=70 => 2,
        71..=280 => 3,
        281..=560 => 4,
        _ => 5,
    };
    match correction {
        Correction::Low => recommended - 1,
        Correction::Medium => recommended,
        Correction::Quartile => recommended + 1,
        Correction::High => recommended + 2,
    }
}

/// The text in the way that takes the least room.
fn segments(text: &str) -> Vec<Segment> {
    let bytes = text.as_bytes().to_vec();
    if bytes.len() > 12 && bytes.iter().all(u8::is_ascii_digit) {
        vec![Segment::numeric(bytes)]
    } else if bytes.iter().all(|b| (b' '..=b'~').contains(b)) {
        vec![Segment::alphanumeric(bytes)]
    } else if bytes.is_ascii() {
        vec![Segment::byte(bytes)]
    } else {
        vec![Segment::eci(UTF_8), Segment::byte(bytes)]
    }
}
