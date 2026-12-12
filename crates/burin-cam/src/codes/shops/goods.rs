//! The codes that carry data for goods, in the form of the GS1 standard.

use super::super::bars::check_digit::with_check_digit;
use super::super::bars::{digits, itf, written};
use super::super::cells::Cells;
use super::super::drawing::{Drawing, RowHeight};
use super::super::encoder::cells;
use super::super::squares;
use super::data_bar::expanded_stacked;
use super::gs1_data::{Gs1Data, SEPARATOR};
use super::{CodeError, CodeKind, CodeOptions, Made};
use anyd::codes::code128::{Code128Encoder, Code128Input};
use anyd::codes::databar::DataBarEncoder;
use anyd::codes::datamatrix::DataMatrixEncoder;
use anyd::codes::dotcode::DotCodeEncoder;

/// The most characters a GS1-128 holds, by its standard.
const MOST_IN_128: usize = 48;
/// The frame round an ITF-14, and the room between it and the bars, in modules.
const FRAME: usize = 5;
const IN_FRAME: usize = 10;

/// A code of data whose numbers are in brackets.
pub(super) fn described(kind: CodeKind, text: &str, options: &CodeOptions) -> Made {
    let data = Gs1Data::read(text)?;
    let bytes = data.joined();
    let drawing = match kind {
        CodeKind::Gs1Qr => squares::goods_qr(&bytes, options)?,
        CodeKind::Gs1DataMatrix => {
            let encoder = DataMatrixEncoder::new();
            let built = encoder.build_gs1(&bytes);
            Drawing::squares(cells(kind, &encoder, built)?)
        }
        CodeKind::Gs1DotCode => {
            let encoder = DotCodeEncoder::new();
            let built = encoder.build_gs1_reduced(&bytes);
            Drawing::Dots(cells(kind, &encoder, built)?)
        }
        CodeKind::DataBarExpanded => {
            let encoder = DataBarEncoder::new();
            let built = encoder.build_expanded(&bytes);
            Drawing::bars(cells(kind, &encoder, built)?)
        }
        CodeKind::DataBarExpandedStacked => expanded_stacked(&bytes)?,
        _ => goods_128(&bytes)?,
    };
    Ok((drawing, data.readable()))
}

/// A pallet's number.
pub(super) fn sscc(text: &str) -> Made {
    let all = written(&with_check_digit(CodeKind::Sscc, digits(CodeKind::Sscc, text)?, 18)?);
    Ok((goods_128(format!("00{all}").as_bytes())?, format!("(00){all}")))
}

fn goods_128(data: &[u8]) -> Result<Drawing, CodeError> {
    if data.len() > MOST_IN_128 {
        return Err(CodeError::TooLong);
    }
    let sign = |byte: &u8| if *byte == SEPARATOR { Code128Input::Fnc1 } else { Code128Input::Data(*byte) };
    let encoder = Code128Encoder::new();
    let built = encoder.build_gs1(&data.iter().map(sign).collect::<Vec<Code128Input>>());
    Ok(Drawing::bars(cells(CodeKind::Gs1_128, &encoder, built)?))
}

/// A box's number, in bars with a frame that keeps a worn plate from being read in part.
pub(super) fn itf14(text: &str) -> Made {
    let all = with_check_digit(CodeKind::Itf14, digits(CodeKind::Itf14, text)?, 14)?;
    let bars = Cells::from_widths(&itf::widths(&all));
    let columns = bars.columns() + 2 * (FRAME + IN_FRAME);
    let dark = |c: usize, r: usize| {
        let in_frame = c < FRAME || c >= columns - FRAME || r != 1;
        let in_bars = c.checked_sub(FRAME + IN_FRAME).is_some_and(|c| c < bars.columns() && bars.is_dark(c, 0));
        in_frame || in_bars
    };
    let frame = RowHeight::Modules(FRAME as f64);
    Ok((Drawing::Rows(Cells::new(columns, 3, dark), vec![frame, RowHeight::Share(1.0), frame]), written(&all)))
}
