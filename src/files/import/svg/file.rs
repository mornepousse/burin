//! The text of an SVG file: packed (.svgz) or not, in the letters the file says.

use crate::base::i18n::tr;

/// The most an unpacked drawing may take, in bytes: past it the file is damaged or made to fill the memory.
const MOST_TEXT: usize = 300_000_000;

/// The drawing's text.
pub(super) fn text_of(bytes: &[u8]) -> Result<String, String> {
    if bytes.starts_with(&[0x1F, 0x8B]) {
        let text = unpacked(bytes).ok_or_else(|| tr("This packed SVG file is damaged.").to_string())?;
        return Ok(crate::files::import::text::decoded(&text));
    }
    Ok(crate::files::import::text::decoded(bytes))
}

/// What a gzip file holds.
fn unpacked(bytes: &[u8]) -> Option<Vec<u8>> {
    let flags = *bytes.get(3)?;
    let mut at = 10;
    // An extra field with its length, then a name and a comment ended by a nought, then a checksum.
    if flags & 4 != 0 {
        at += 2 + u16::from_le_bytes([*bytes.get(at)?, *bytes.get(at + 1)?]) as usize;
    }
    for flag in [8, 16] {
        if flags & flag != 0 {
            at += bytes.get(at..)?.iter().position(|b| *b == 0)? + 1;
        }
    }
    if flags & 2 != 0 {
        at += 2;
    }
    miniz_oxide::inflate::decompress_to_vec_with_limit(bytes.get(at..)?, MOST_TEXT).ok()
}
