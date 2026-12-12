//! Pharmacode, which only holds a number: it tells the machines that fill boxes which is which.

use super::super::cells::Cells;
use super::super::drawing::{Drawing, RowHeight};
use super::super::encoder::{cells, Made};
use super::{CodeError, CodeKind};
use anyd::codes::pharmacode::PharmacodeEncoder;

/// The numbers one track holds, and two.
const ONE_TRACK: [u32; 2] = [3, 131_070];
const TWO_TRACKS: [u32; 2] = [4, 64_570_080];

pub(super) fn code(kind: CodeKind, text: &str) -> Made {
    let text = text.trim();
    let [least, most] = if kind == CodeKind::Pharmacode { ONE_TRACK } else { TWO_TRACKS };
    if !text.bytes().all(|b| b.is_ascii_digit()) {
        return Err(CodeError::Form(kind));
    }
    let number = text.parse().ok().filter(|n| (least..=most).contains(n)).ok_or(CodeError::Range { kind, least, most })?;
    let drawing = if kind == CodeKind::Pharmacode {
        let encoder = PharmacodeEncoder::new();
        let built = encoder.build(number);
        Drawing::bars(cells(kind, &encoder, built)?)
    } else {
        two_tracks(number)
    };
    Ok((drawing, number.to_string()))
}

/// Each bar is in the lower track (1), the upper one (2) or both (3): the digits of the number in
/// base 3, without any 0.
fn two_tracks(number: u32) -> Drawing {
    let mut bars = Vec::new();
    let mut left = number;
    while left > 0 {
        let bar = (left - 1) % 3 + 1;
        bars.push(bar);
        left = (left - bar) / 3;
    }
    bars.reverse();
    let dark = |c: usize, r: usize| c.is_multiple_of(2) && (bars[c / 2] == 3 || bars[c / 2] == if r == 0 { 2 } else { 1 });
    Drawing::Rows(Cells::new(bars.len() * 2 - 1, 2, dark), vec![RowHeight::Share(0.5); 2])
}
