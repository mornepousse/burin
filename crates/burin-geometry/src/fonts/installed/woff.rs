//! Fonts packed for web pages (WOFF): the same tables as any font's file, each compressed.

/// The length of a packed font's heading, and of what it says of each table.
const HEADING: usize = 44;
const ENTRY: usize = 20;

/// The most a font's table may hold unpacked: more is no font.
const LARGEST_UNPACKED: usize = 64 << 20;

/// The font's file as it was before it was packed. None when it is damaged.
pub(super) fn unpacked(bytes: &[u8]) -> Option<Vec<u8>> {
    let be32 = |at: usize| bytes.get(at..at + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
    let count = usize::from(u16::from_be_bytes([*bytes.get(12)?, *bytes.get(13)?]));
    let flavour = bytes.get(4..8)?;
    // The heading of a plain font's file, then one entry a table: tag, checksum, place, length.
    let power = count.checked_ilog2()?;
    let range = 16usize << power;
    let mut out = flavour.to_vec();
    for value in [count, range, power as usize, (count * 16).checked_sub(range)?] {
        out.extend(u16::try_from(value).ok()?.to_be_bytes());
    }
    let mut tables = Vec::new();
    for i in 0..count {
        let at = HEADING + i * ENTRY;
        let (place, packed, length) = (be32(at + 4)? as usize, be32(at + 8)? as usize, be32(at + 12)? as usize);
        let data = bytes.get(place..place.checked_add(packed)?)?;
        let table = if packed < length {
            miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(data, length.min(LARGEST_UNPACKED)).ok()?
        } else {
            data.to_vec()
        };
        let start = 12 + count * 16 + tables.len();
        out.extend(bytes.get(at..at + 4)?);
        out.extend(bytes.get(at + 16..at + 20)?);
        out.extend(u32::try_from(start).ok()?.to_be_bytes());
        out.extend(u32::try_from(table.len()).ok()?.to_be_bytes());
        tables.extend(&table);
        // Each table starts on a multiple of four.
        tables.resize(tables.len().next_multiple_of(4), 0);
        if tables.len() > LARGEST_UNPACKED {
            return None;
        }
    }
    out.extend(tables);
    Some(out)
}
