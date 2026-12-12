//! The GS1 DataBar codes of an article's number alone, and how tall the rows of a stacked one are.

use super::super::bars::check_digit::with_check_digit;
use super::super::bars::{digits, written};
use super::super::drawing::{Drawing, RowHeight};
use super::super::encoder::cells;
use super::{CodeError, CodeKind, Made};
use anyd::codes::databar::DataBarEncoder;

/// How many modules tall each row is, the top one first (ISO/IEC 24724).
const STACKED: [f64; 3] = [5.0, 1.0, 7.0];
const STACKED_OMNI: [f64; 5] = [33.0, 1.0, 1.0, 1.0, 33.0];
/// A row of the expanded one, then the three that keep it apart from the next.
const EXPANDED: [f64; 4] = [34.0, 1.0, 1.0, 1.0];

pub(super) fn code(kind: CodeKind, text: &str) -> Made {
    let all = written(&with_check_digit(kind, digits(kind, text)?, 14)?);
    let without_check = &all.as_bytes()[..13];
    if kind == CodeKind::DataBarLimited && without_check[0] > b'1' {
        return Err(CodeError::Form(kind));
    }
    let encoder = DataBarEncoder::new();
    let built = match kind {
        CodeKind::DataBarStacked => encoder.build_stacked(without_check),
        CodeKind::DataBarStackedOmni => encoder.build_stacked_omni(without_check),
        CodeKind::DataBarLimited => encoder.build_limited(without_check),
        _ => encoder.build_omni(without_check),
    };
    let cells = cells(kind, &encoder, built)?;
    let drawing = match kind {
        CodeKind::DataBarStacked => Drawing::Rows(cells, STACKED.map(RowHeight::Modules).to_vec()),
        CodeKind::DataBarStackedOmni => Drawing::Rows(cells, STACKED_OMNI.map(RowHeight::Modules).to_vec()),
        _ => Drawing::bars(cells),
    };
    Ok((drawing, format!("(01){all}")))
}

/// The expanded one on several rows, from data for goods.
pub(super) fn expanded_stacked(data: &[u8]) -> Result<Drawing, CodeError> {
    let encoder = DataBarEncoder::new();
    let built = encoder.build_expanded_stacked(data, 2);
    let cells = cells(CodeKind::DataBarExpandedStacked, &encoder, built)?;
    let heights = (0..cells.rows()).map(|r| RowHeight::Modules(EXPANDED[r % EXPANDED.len()])).collect();
    Ok(Drawing::Rows(cells, heights))
}
