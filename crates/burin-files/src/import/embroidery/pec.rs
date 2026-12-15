//! The stitch block of .pes and .pec files: moves of one or two bytes each, with their jumps,
//! changes of thread and end.

use super::needle::Needle;
use burin_base::i18n::tr;

/// Where a .pec file's block begins, after its 8 bytes of name and version.
pub(super) const PEC_FILE_BLOCK: usize = 8;
/// Where a .pes file says, in 4 bytes, where its stitch block is.
const PES_BLOCK_AT: usize = 8;
/// The stitches' place in the block, after its label, its threads and the size of its picture.
const STITCHES: usize = 0x210;
/// The two bytes that end the stitches.
const END: [u8; 2] = [0xFF, 0x00];
/// The two bytes, followed by one more, that change the thread.
const CHANGE: [u8; 2] = [0xFE, 0xB0];
/// A move's first bit when it is written in two bytes, twelve bits long.
const LONG: u8 = 0x80;
/// The bits of a long move that make it a jump or a cut of the thread.
const NOT_SEWN: u8 = 0x30;

/// The needle's runs from a .pes file, whose stitch block is where its header says.
pub(super) fn read_pes(bytes: &[u8]) -> Result<(Needle, bool), String> {
    let at = bytes.get(PES_BLOCK_AT..PES_BLOCK_AT + 4).and_then(|b| b.try_into().ok()).map(u32::from_le_bytes);
    let at = at.ok_or_else(|| tr("This embroidery file is cut short: it holds no stitches.").to_string())?;
    read(bytes, at as usize)
}

/// The needle's runs from the stitch block at `block`, and whether it came to its end mark. Y
/// goes down in the file, up on the sheet.
pub(super) fn read(bytes: &[u8], block: usize) -> Result<(Needle, bool), String> {
    let start = block.checked_add(STITCHES).filter(|s| *s <= bytes.len());
    let start = start.ok_or_else(|| tr("This embroidery file is cut short: it holds no stitches.").to_string())?;
    let mut needle = Needle::default();
    let mut at = start;
    loop {
        let (Some(&a), Some(&b)) = (bytes.get(at), bytes.get(at + 1)) else { return Ok((needle, false)) };
        if [a, b] == END {
            return Ok((needle, true));
        }
        if [a, b] == CHANGE {
            needle.change_thread();
            at += 3;
            continue;
        }
        let Some((x, x_free, after_x)) = coordinate(bytes, at) else { return Ok((needle, false)) };
        let Some((y, y_free, after_y)) = coordinate(bytes, after_x) else { return Ok((needle, false)) };
        at = after_y;
        if x_free || y_free {
            needle.jump([x, -y]);
        } else {
            needle.stitch([x, -y]);
        }
    }
}

/// One move along an axis at `at`: in tenths of a millimetre, whether it isn't sewn, and where the
/// next begins.
fn coordinate(bytes: &[u8], at: usize) -> Option<(f64, bool, usize)> {
    let first = *bytes.get(at)?;
    if first & LONG == 0 {
        let value = if first > 63 { i32::from(first) - 128 } else { i32::from(first) };
        return Some((f64::from(value), false, at + 1));
    }
    let second = *bytes.get(at + 1)?;
    let value = (i32::from(first & 0x0F) << 8) | i32::from(second);
    let value = if value > 0x7FF { value - 0x1000 } else { value };
    Some((f64::from(value), first & NOT_SEWN != 0, at + 2))
}
