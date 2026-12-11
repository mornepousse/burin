//! Code 39: capitals, digits and a few signs, each in nine bars and gaps of which three are wide.

use super::{CodeError, CodeKind};

/// What it holds, in the order of `PATTERNS` and of the check character's sum.
const CHARACTERS: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ-. $/+%";
/// Each character's nine bars and gaps, a 1 where it is wide, the first one the highest bit.
const PATTERNS: [u16; 43] = [
    0x034, 0x121, 0x061, 0x160, 0x031, 0x130, 0x070, 0x025, 0x124, 0x064, // 0 to 9
    0x109, 0x049, 0x148, 0x019, 0x118, 0x058, 0x00D, 0x10C, 0x04C, 0x01C, // A to J
    0x103, 0x043, 0x142, 0x013, 0x112, 0x052, 0x007, 0x106, 0x046, 0x016, // K to T
    0x181, 0x0C1, 0x1C0, 0x091, 0x190, 0x0D0, // U to Z
    0x085, 0x184, 0x0C4, 0x0A8, 0x0A2, 0x08A, 0x02A, // the signs
];
/// The star both ends of the code are marked with.
const STAR: u16 = 0x094;
/// How many times as wide as a thin bar a wide one is.
const WIDE_BAR: u8 = 3;

pub(in crate::cam::codes) fn widths(text: &str, check: bool) -> Result<(Vec<u8>, String), CodeError> {
    let mut places = text
        .chars()
        .map(|c| CHARACTERS.find(c).ok_or(CodeError::Character(CodeKind::Code39, c)))
        .collect::<Result<Vec<usize>, CodeError>>()?;
    let mut readable = text.to_string();
    if check {
        let place = places.iter().sum::<usize>() % PATTERNS.len();
        places.push(place);
        readable.push(char::from(CHARACTERS.as_bytes()[place]));
    }
    let mut widths = Vec::new();
    for pattern in [STAR].into_iter().chain(places.iter().map(|p| PATTERNS[*p])).chain([STAR]) {
        if !widths.is_empty() {
            widths.push(1);
        }
        widths.extend((0..9).rev().map(|bit| if pattern >> bit & 1 == 1 { WIDE_BAR } else { 1 }));
    }
    Ok((widths, readable))
}
