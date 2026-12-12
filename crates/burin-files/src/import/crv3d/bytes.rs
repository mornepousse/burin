//! Numbers and text read at a place in a stream of bytes.

pub(super) fn text_at(d: &[u8], at: usize) -> Option<(String, usize)> {
    if d.get(at..at + 3)? != [0xFF, 0xFE, 0xFF] {
        return None;
    }
    // The length takes one byte; 0xFF means a two-byte length follows, and 0xFFFF a four-byte one,
    // so text of 255 letters or more (a toolpath's notes, say) reads too.
    let (len, from) = match *d.get(at + 3)? {
        0xFF => match u16_at(d, at + 4)? {
            0xFFFF => (u32_at(d, at + 6)? as usize, at + 10),
            n => (n as usize, at + 6),
        },
        n => (n as usize, at + 4),
    };
    let raw = d.get(from..from.checked_add(len.checked_mul(2)?)?)?;
    let units: Vec<u16> = raw.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
    Some((String::from_utf16_lossy(&units), from + len * 2))
}

pub(super) fn u16_at(d: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(d.get(at..at + 2)?.try_into().ok()?))
}

pub(super) fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

pub(super) fn f32_at(d: &[u8], at: usize) -> Option<f32> {
    Some(f32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

pub(super) fn f64_at(d: &[u8], at: usize) -> Option<f64> {
    Some(f64::from_le_bytes(d.get(at..at + 8)?.try_into().ok()?))
}
