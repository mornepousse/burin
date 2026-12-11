//! The code of punched tapes (EIA), in which some board programs still write their drill files.

/// Each character the code has, and its byte.
#[rustfmt::skip]
const CODE: &[(u8, u8)] = &[
    (b'1', 0x01), (b'2', 0x02), (b'3', 0x13), (b'4', 0x04), (b'5', 0x15), (b'6', 0x16), (b'7', 0x07), (b'8', 0x08), (b'9', 0x19),
    (b'0', 0x20), (b'A', 0x61), (b'B', 0x62), (b'C', 0x73), (b'D', 0x64), (b'E', 0x75), (b'F', 0x76), (b'G', 0x67), (b'H', 0x68),
    (b'I', 0x79), (b'J', 0x51), (b'K', 0x52), (b'L', 0x43), (b'M', 0x54), (b'N', 0x45), (b'O', 0x46), (b'P', 0x57), (b'Q', 0x58),
    (b'R', 0x49), (b'S', 0x32), (b'T', 0x23), (b'U', 0x34), (b'V', 0x25), (b'W', 0x26), (b'X', 0x37), (b'Y', 0x38), (b'Z', 0x29),
    (b'.', 0x6B), (b'-', 0x40), (b'+', 0x70), (b',', 0x3B), (b'%', 0x0B), (b' ', 0x10), (b'\n', END_OF_LINE),
];
/// The byte that ends a line.
const END_OF_LINE: u8 = 0x80;
/// How far the first line may go, in bytes.
const LONGEST_LINE: usize = 200;

/// The text of a drill file written in the tapes' code; none when it isn't.
pub(super) fn decoded(bytes: &[u8]) -> Option<String> {
    bytes.iter().take(LONGEST_LINE).find(|b| **b == END_OF_LINE)?;
    // Nothing is punched on a tape's blank ends.
    bytes.iter().filter(|b| **b != 0).map(|b| CODE.iter().find(|(_, code)| code == b).map(|(c, _)| *c as char)).collect()
}
