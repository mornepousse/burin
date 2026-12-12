//! The bar codes of industry and libraries whose patterns come from the `anyd` crate.

use super::super::drawing::Drawing;
use super::super::encoder::{cells, Made};
use super::check_digit::check_digit;
use super::{digits, written, CodeError, CodeKind, CodeOptions};
use anyd::codes::codabar::CodabarEncoder;
use anyd::codes::code11::Code11Encoder;
use anyd::codes::code39::Code39Encoder;
use anyd::codes::code93::Code93Encoder;
use anyd::codes::msi::{MsiCheck, MsiEncoder};
use anyd::codes::telepen::TelepenEncoder;
use anyd::codes::twoof5::TwoOf5Encoder;
use anyd::Symbology;

/// The longest Code 11 that needs only one check character.
const ONE_CHECK_CODE_11: usize = 10;

pub(super) fn code(kind: CodeKind, text: &str, options: &CodeOptions) -> Made {
    match kind {
        CodeKind::Codabar => codabar(text),
        CodeKind::Msi => msi(text, options.check_digit),
        CodeKind::Plessey => plessey(text),
        CodeKind::Industrial25 | CodeKind::Iata25 | CodeKind::Matrix25 => two_of_5(kind, text, options.check_digit),
        _ => signs(kind, text, options.check_digit),
    }
}

/// The codes that hold the signs of a keyboard, or some of them.
fn signs(kind: CodeKind, text: &str, check: bool) -> Made {
    let bytes = text.as_bytes();
    if !text.is_ascii() {
        return Err(CodeError::Form(kind));
    }
    let cells = match kind {
        CodeKind::Code93 => {
            let encoder = Code93Encoder::new();
            let built = encoder.build(bytes, true);
            cells(kind, &encoder, built)?
        }
        CodeKind::Code11 => {
            let encoder = Code11Encoder::new();
            let built = encoder.build(bytes, if bytes.len() > ONE_CHECK_CODE_11 { 2 } else { 1 });
            cells(kind, &encoder, built)?
        }
        CodeKind::Telepen => {
            let encoder = TelepenEncoder::new();
            let built = encoder.build(bytes, true);
            cells(kind, &encoder, built)?
        }
        _ => {
            let encoder = Code39Encoder::new();
            let built = encoder.build(bytes, true, check);
            cells(kind, &encoder, built)?
        }
    };
    Ok((Drawing::bars(cells), text.to_string()))
}

/// Codabar, between two letters from A to D: an A at each end when there are none.
fn codabar(text: &str) -> Made {
    let text = text.trim().to_ascii_uppercase();
    let guard = |b: &u8| (b'A'..=b'D').contains(b);
    let (start, inside, stop) = match text.as_bytes() {
        [start, inside @ .., stop] if guard(start) && guard(stop) => (*start, inside, *stop),
        inside => (b'A', inside, b'A'),
    };
    if inside.is_empty() || !inside.iter().all(|b| b.is_ascii_digit() || b"-$:/.+".contains(b)) {
        return Err(CodeError::Form(CodeKind::Codabar));
    }
    let encoder = CodabarEncoder::new();
    let built = encoder.build(start, inside, stop);
    Ok((Drawing::bars(cells(CodeKind::Codabar, &encoder, built)?), text))
}

fn msi(text: &str, check: bool) -> Made {
    let mut all = digits(CodeKind::Msi, text)?;
    let encoder = MsiEncoder::new();
    let built = encoder.build_msi(written(&all).as_bytes(), if check { MsiCheck::Mod10 } else { MsiCheck::None });
    let cells = cells(CodeKind::Msi, &encoder, built)?;
    if check {
        all.push(luhn(&all));
    }
    Ok((Drawing::bars(cells), written(&all)))
}

/// MSI's check digit: from the last, every other digit twice, the tens and units of it added up.
fn luhn(digits: &[u8]) -> u8 {
    let twice = |d: u8| d * 2 / 10 + d * 2 % 10;
    let sum: u32 = digits.iter().rev().enumerate().map(|(k, d)| u32::from(if k % 2 == 0 { twice(*d) } else { *d })).sum();
    ((10 - sum % 10) % 10) as u8
}

fn plessey(text: &str) -> Made {
    let text = text.trim().to_ascii_uppercase();
    if !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(CodeError::Form(CodeKind::Plessey));
    }
    let encoder = MsiEncoder::new();
    let built = encoder.build_plessey(text.as_bytes());
    Ok((Drawing::bars(cells(CodeKind::Plessey, &encoder, built)?), text))
}

fn two_of_5(kind: CodeKind, text: &str, check: bool) -> Made {
    let mut all = digits(kind, text)?;
    if check {
        all.push(check_digit(&all));
    }
    let symbology = match kind {
        CodeKind::Industrial25 => Symbology::Std2of5,
        CodeKind::Iata25 => Symbology::Iata2of5,
        _ => Symbology::Matrix2of5,
    };
    let readable = written(&all);
    let encoder = TwoOf5Encoder::new();
    let built = encoder.build(symbology, readable.as_bytes());
    Ok((Drawing::bars(cells(kind, &encoder, built)?), readable))
}
