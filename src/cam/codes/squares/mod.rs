//! The codes that aren't bars: squares, dots and hexagons.

use super::drawing::Drawing;
use super::encoder::Made;
use super::{CodeError, CodeKind, CodeOptions};

mod aztec;
mod data_matrix;
mod dot_code;
mod han_xin;
mod maxi_code;
mod pdf417;
mod qr;
mod small_qr;

pub(super) use data_matrix::square as data_matrix;
pub(super) use qr::{code as qr, goods as goods_qr};

/// The code, and its text.
pub(super) fn encoded(kind: CodeKind, text: &str, options: &CodeOptions) -> Made {
    let drawing = match kind {
        CodeKind::MicroQr => small_qr::micro(text, options)?,
        CodeKind::RectQr => small_qr::rectangular(text, options)?,
        CodeKind::DataMatrix => data_matrix::square(text, options)?,
        CodeKind::DataMatrixRect => data_matrix::rectangular(text)?,
        CodeKind::Aztec => aztec::code(text)?,
        CodeKind::AztecRune => aztec::rune(text)?,
        CodeKind::Pdf417 => pdf417::full(text, options)?,
        CodeKind::MicroPdf417 => pdf417::micro(text)?,
        CodeKind::MaxiCode => maxi_code::code(text)?,
        CodeKind::HanXin => han_xin::code(text, options)?,
        CodeKind::DotCode => dot_code::code(text)?,
        _ => qr::code(text, options)?,
    };
    Ok((drawing, text.to_string()))
}

/// The text as one byte for each letter, as the languages of Western Europe are written.
fn western(kind: CodeKind, text: &str) -> Result<Vec<u8>, CodeError> {
    text.chars().map(|c| u8::try_from(u32::from(c)).map_err(|_| CodeError::Form(kind))).collect()
}
