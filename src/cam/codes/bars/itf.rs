//! ITF: digits two by two, the first in the bars and the second in the gaps between them.

use super::check_digit::check_digit;
use super::{digits, written, CodeError, CodeKind};

/// Which of each digit's five bars are wide.
const WIDE: [[u8; 5]; 10] = [
    [0, 0, 1, 1, 0],
    [1, 0, 0, 0, 1],
    [0, 1, 0, 0, 1],
    [1, 1, 0, 0, 0],
    [0, 0, 1, 0, 1],
    [1, 0, 1, 0, 0],
    [0, 1, 1, 0, 0],
    [0, 0, 0, 1, 1],
    [1, 0, 0, 1, 0],
    [0, 1, 0, 1, 0],
];
/// How many times as wide as a thin bar a wide one is.
const WIDE_BAR: u8 = 3;

pub(super) fn coded(text: &str, check: bool) -> Result<(Vec<u8>, String), CodeError> {
    let mut all = digits(CodeKind::Itf, text)?;
    if check {
        all.push(check_digit(&all));
    }
    if all.len() % 2 == 1 {
        return Err(CodeError::OddDigits);
    }
    Ok((widths(&all), written(&all)))
}

/// The bars of an even number of digits.
pub(in crate::cam::codes) fn widths(all: &[u8]) -> Vec<u8> {
    let width = |wide: u8| if wide == 1 { WIDE_BAR } else { 1 };
    let mut widths = vec![1; 4];
    for pair in all.chunks(2) {
        let (bars, gaps) = (WIDE[pair[0] as usize], WIDE[pair[1] as usize]);
        widths.extend(bars.iter().zip(gaps).flat_map(|(bar, gap)| [width(*bar), width(gap)]));
    }
    widths.extend([WIDE_BAR, 1, 1]);
    widths
}
