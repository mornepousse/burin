//! The files inside a zip archive.

/// The most an unpacked file may take, in bytes: past it the archive is damaged or made to fill the memory.
const MOST_UNPACKED: usize = 500_000_000;
/// What starts the list's end, and each entry of the list.
const END: &[u8] = b"PK\x05\x06";
const ENTRY: &[u8] = b"PK\x01\x02";

/// An archive: its bytes, and where each file inside lies.
pub(super) struct Archive<'a> {
    bytes: &'a [u8],
    entries: Vec<Entry>,
}

/// A file inside: its name, whether it is packed, how long it is there, and where its own head is.
struct Entry {
    name: String,
    packed: bool,
    length: usize,
    head: usize,
}

impl<'a> Archive<'a> {
    /// The archive in some bytes; none when they hold no list of files.
    pub(super) fn open(bytes: &'a [u8]) -> Option<Archive<'a>> {
        let end = bytes.windows(4).rposition(|w| w == END)?;
        let mut at = u32_at(bytes, end + 16)?;
        let mut entries = Vec::new();
        while bytes.get(at..at.checked_add(4)?) == Some(ENTRY) {
            let [name, extra, comment] = [28, 30, 32].map(|k| u16_at(bytes, at + k).unwrap_or(0));
            entries.push(Entry {
                name: String::from_utf8_lossy(bytes.get(at + 46..at + 46 + name)?).into_owned(),
                packed: u16_at(bytes, at + 10)? == 8,
                length: u32_at(bytes, at + 20)?,
                head: u32_at(bytes, at + 42)?,
            });
            at += 46 + name + extra + comment;
        }
        Some(Archive { bytes, entries })
    }

    pub(super) fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|e| e.name.as_str())
    }

    /// The text of a file inside.
    pub(super) fn text(&self, name: &str) -> Option<String> {
        let entry = self.entries.iter().find(|e| e.name.eq_ignore_ascii_case(name))?;
        let from = entry.head + 30 + u16_at(self.bytes, entry.head + 26)? + u16_at(self.bytes, entry.head + 28)?;
        let data = self.bytes.get(from..from.checked_add(entry.length)?)?;
        if !entry.packed {
            return Some(crate::files::import::text::decoded(data));
        }
        Some(crate::files::import::text::decoded(&miniz_oxide::inflate::decompress_to_vec_with_limit(data, MOST_UNPACKED).ok()?))
    }
}

fn u16_at(bytes: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(bytes.get(at..at.checked_add(2)?)?.try_into().ok()?) as usize)
}

fn u32_at(bytes: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(bytes.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize)
}
