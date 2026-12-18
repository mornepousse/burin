//! The compound document a project file is: a small file system inside one file.

use super::bytes::{u16_at, u32_at};
use std::collections::HashSet;

#[cfg(test)]
#[path = "compound_tests.rs"]
mod tests;

/// Sector numbers from this one up are marks (end of chain, free, table), not places in the file.
const FIRST_SECTOR_MARK: u32 = 0xFFFF_FFFC;

/// A compound document: a small file system inside one file.
pub(super) struct Compound<'a> {
    bytes: &'a [u8],
    sector: usize,
    mini_sector: usize,
    cutoff: u64,
    fat: Vec<u32>,
    mini_fat: Vec<u32>,
    mini: Vec<u8>,
    entries: Vec<Option<Entry>>,
}

impl<'a> Compound<'a> {
    fn sector_data(bytes: &[u8], size: usize, index: u32) -> Option<&[u8]> {
        // A sector past the end of a cut-short file reads as empty: what remains may still be whole.
        let from = (index as usize).checked_add(1)?.checked_mul(size)?;
        Some(bytes.get(from..from.saturating_add(size).min(bytes.len())).unwrap_or(&[]))
    }

    /// Follows a chain of sectors, stopping at the end or at a sector met before (a loop in a
    /// damaged file): each sector comes once at most.
    fn chain(fat: &[u32], start: u32) -> Vec<u32> {
        let mut out = Vec::new();
        let mut seen = vec![false; fat.len()];
        let mut at = start;
        while at < FIRST_SECTOR_MARK {
            let i = at as usize;
            if seen.get(i) == Some(&true) {
                break;
            }
            out.push(at);
            match fat.get(i) {
                Some(next) => {
                    seen[i] = true;
                    at = *next;
                }
                None => break,
            }
        }
        out
    }

    pub(super) fn open(bytes: &'a [u8]) -> Option<Compound<'a>> {
        if bytes.get(..8)? != [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1] {
            return None;
        }
        let sector = 1usize << u16_at(bytes, 30)?.min(16);
        let mini_sector = 1usize << u16_at(bytes, 32)?.min(16);
        let dir_start = u32_at(bytes, 48)?;
        let cutoff = u32_at(bytes, 56)? as u64;
        let mini_fat_start = u32_at(bytes, 60)?;
        let fat = Self::fat(bytes, sector, Self::fat_sectors(bytes, sector)?)?;
        let entries = Self::entries(&Self::chained(bytes, sector, &fat, dir_start)?)?;
        let mini = match entries.first() {
            Some(Some(root)) => Self::chained(bytes, sector, &fat, root.start)?,
            _ => Vec::new(),
        };
        let mini_fat = words(&Self::chained(bytes, sector, &fat, mini_fat_start)?);
        Some(Compound { bytes, sector, mini_sector, cutoff, fat, mini_fat, mini, entries })
    }

    /// The sectors holding the table of sectors: those the header names, then those of the
    /// extended table. That table has no more sectors than the file, and none twice.
    fn fat_sectors(bytes: &[u8], sector: usize) -> Option<Vec<u32>> {
        let mut difat_at = u32_at(bytes, 68)?;
        let difat_count = u32_at(bytes, 72)?;
        let mut fat_sectors: Vec<u32> = (0..109).filter_map(|i| u32_at(bytes, 76 + i * 4)).collect();
        let file_sectors = bytes.len() / sector + 1;
        let mut difat_seen = HashSet::new();
        for _ in 0..(difat_count as usize).min(file_sectors) {
            if !difat_seen.insert(difat_at) {
                break;
            }
            let s = Self::sector_data(bytes, sector, difat_at)?;
            let words = words(s);
            let (next, rest) = words.split_last()?;
            fat_sectors.extend_from_slice(rest);
            difat_at = *next;
        }
        Some(fat_sectors)
    }

    /// The table of sectors. A sector of it named twice is read once: the table is never longer
    /// than the file.
    fn fat(bytes: &[u8], sector: usize, fat_sectors: Vec<u32>) -> Option<Vec<u32>> {
        let mut fat = Vec::new();
        let mut fat_seen = HashSet::new();
        for s in fat_sectors.into_iter().filter(|s| *s < FIRST_SECTOR_MARK) {
            if fat_seen.insert(s) {
                fat.extend(words(Self::sector_data(bytes, sector, s)?));
            }
        }
        Some(fat)
    }

    /// The bytes of the sectors chained from `start`, in order.
    fn chained(bytes: &[u8], sector: usize, fat: &[u32], start: u32) -> Option<Vec<u8>> {
        let mut out = Vec::new();
        for s in Self::chain(fat, start) {
            out.extend_from_slice(Self::sector_data(bytes, sector, s)?);
        }
        Some(out)
    }

    /// The directory's entries, none where an entry's name can't be.
    fn entries(directory: &[u8]) -> Option<Vec<Option<Entry>>> {
        let mut entries = Vec::new();
        for e in directory.as_chunks::<128>().0 {
            let len = u16_at(e, 64)? as usize;
            if !(2..=64).contains(&len) {
                entries.push(None);
                continue;
            }
            let name: Vec<u16> = e[..len - 2].as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
            entries.push(Some(Entry {
                name: String::from_utf16_lossy(&name),
                kind: e[66],
                left: u32_at(e, 68)?,
                right: u32_at(e, 72)?,
                child: u32_at(e, 76)?,
                start: u32_at(e, 116)?,
                size: u32_at(e, 120)? as u64,
            }));
        }
        Some(entries)
    }

    /// Looks for a name among the siblings under `node`, which are kept as a tree: the left
    /// side first, each entry once, without going deeper into the program's stack.
    fn find_among(&self, node: u32, name: &str) -> Option<&Entry> {
        let mut seen = HashSet::new();
        let mut waiting = vec![node];
        while let Some(n) = waiting.pop() {
            if !seen.insert(n) {
                continue;
            }
            let Some(Some(e)) = self.entries.get(n as usize) else { continue };
            if e.name == name {
                return Some(e);
            }
            waiting.push(e.right);
            waiting.push(e.left);
        }
        None
    }

    /// The contents of the stream at `folder/name`.
    pub(super) fn stream(&self, folder: &str, name: &str) -> Option<Vec<u8>> {
        let root = self.entries.first()?.as_ref()?;
        let dir = self.find_among(root.child, folder)?;
        if !matches!(dir.kind, 1 | 5) {
            return None;
        }
        let e = self.find_among(dir.child, name)?;
        let size = e.size as usize;
        // The size the file says, but never more than the file holds.
        let mut out = Vec::with_capacity(size.min(self.bytes.len()));
        if e.size < self.cutoff {
            for s in Self::chain(&self.mini_fat, e.start) {
                if out.len() >= size {
                    break;
                }
                let Some(from) = (s as usize).checked_mul(self.mini_sector) else { break };
                out.extend_from_slice(self.mini.get(from..from.saturating_add(self.mini_sector).min(self.mini.len())).unwrap_or(&[]));
            }
        } else {
            for s in Self::chain(&self.fat, e.start) {
                if out.len() >= size {
                    break;
                }
                out.extend_from_slice(Self::sector_data(self.bytes, self.sector, s)?);
            }
        }
        out.truncate(size);
        Some(out)
    }
}

#[derive(Clone)]
struct Entry {
    name: String,
    kind: u8,
    left: u32,
    right: u32,
    child: u32,
    start: u32,
    size: u64,
}

/// Little-endian 32-bit words, as the tables hold them.
fn words(s: &[u8]) -> Vec<u32> {
    s.as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect()
}
