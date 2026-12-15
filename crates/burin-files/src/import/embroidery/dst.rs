//! Stitch files of three bytes a stitch (.dst): a header of 512 bytes, then each stitch's move,
//! jump, change of thread or end.

use super::needle::Needle;
use burin_base::i18n::tr;

/// The bytes before the stitches.
const HEADER: usize = 512;
/// What the header begins with.
const LABEL: &[u8] = b"LA:";
/// The bits of a stitch's last byte that mark the end of the stitches.
const END: u8 = 0xF3;
/// The bits that mark a change of thread.
const CHANGE: u8 = 0xC3;
/// The bits that mark a jump, the needle moving without sewing.
const JUMP: u8 = 0x83;
/// Each bit of a stitch's three bytes, by byte and bit, and the move it stands for along X and Y,
/// in tenths of a millimetre.
const MOVES: [(usize, u8, [f64; 2]); 20] = [
    (0, 0x01, [1.0, 0.0]),
    (0, 0x02, [-1.0, 0.0]),
    (0, 0x04, [9.0, 0.0]),
    (0, 0x08, [-9.0, 0.0]),
    (0, 0x80, [0.0, 1.0]),
    (0, 0x40, [0.0, -1.0]),
    (0, 0x20, [0.0, 9.0]),
    (0, 0x10, [0.0, -9.0]),
    (1, 0x01, [3.0, 0.0]),
    (1, 0x02, [-3.0, 0.0]),
    (1, 0x04, [27.0, 0.0]),
    (1, 0x08, [-27.0, 0.0]),
    (1, 0x80, [0.0, 3.0]),
    (1, 0x40, [0.0, -3.0]),
    (1, 0x20, [0.0, 27.0]),
    (1, 0x10, [0.0, -27.0]),
    (2, 0x04, [81.0, 0.0]),
    (2, 0x08, [-81.0, 0.0]),
    (2, 0x20, [0.0, 81.0]),
    (2, 0x10, [0.0, -81.0]),
];

/// The needle's runs, and whether the file came to its end mark.
pub(super) fn read(bytes: &[u8]) -> Result<(Needle, bool), String> {
    let header = bytes.get(..HEADER).ok_or_else(|| tr("This embroidery file is cut short: it holds no stitches.").to_string())?;
    if !header.starts_with(LABEL) {
        return Err(tr("This is not an embroidery file Burin can read.").into());
    }
    let mut needle = Needle::default();
    for record in bytes[HEADER..].as_chunks::<3>().0 {
        let d = step(record);
        let last = record[2];
        if last & END == END {
            return Ok((needle, true));
        } else if last & CHANGE == CHANGE {
            needle.change_thread();
            needle.jump(d);
        } else if last & JUMP == JUMP {
            needle.jump(d);
        } else {
            needle.stitch(d);
        }
    }
    Ok((needle, false))
}

/// The move one stitch's three bytes say.
fn step(record: &[u8; 3]) -> [f64; 2] {
    let mut d = [0.0, 0.0];
    for (byte, bit, by) in MOVES {
        if record.get(byte).is_some_and(|b| b & bit != 0) {
            d = [d[0] + by[0], d[1] + by[1]];
        }
    }
    d
}
