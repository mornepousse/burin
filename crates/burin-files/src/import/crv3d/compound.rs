//! The compound document a project file is: a small file system inside one file.

use super::bytes::{u16_at, u32_at};
use std::collections::HashSet;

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
    fn sector_data(bytes: &'a [u8], size: usize, index: u32) -> Option<&'a [u8]> {
        // A sector past the end of a cut-short file reads as empty: what remains may still be whole.
        let from = (index as usize + 1).checked_mul(size)?;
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
        let mut difat_at = u32_at(bytes, 68)?;
        let difat_count = u32_at(bytes, 72)?;
        let mut fat_sectors: Vec<u32> = (0..109).filter_map(|i| u32_at(bytes, 76 + i * 4)).collect();
        // The extended table has no more sectors than the file, and none twice.
        let file_sectors = bytes.len() / sector + 1;
        let mut difat_seen = HashSet::new();
        for _ in 0..(difat_count as usize).min(file_sectors) {
            if !difat_seen.insert(difat_at) {
                break;
            }
            let s = Self::sector_data(bytes, sector, difat_at)?;
            let words: Vec<u32> = s.as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect();
            let (next, rest) = words.split_last()?;
            fat_sectors.extend_from_slice(rest);
            difat_at = *next;
        }
        let words = |s: &[u8]| s.as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect::<Vec<u32>>();
        let mut fat = Vec::new();
        // A sector of the table named twice is read once: the table is never longer than the file.
        let mut fat_seen = HashSet::new();
        for s in fat_sectors.into_iter().filter(|s| *s < FIRST_SECTOR_MARK) {
            if fat_seen.insert(s) {
                fat.extend(words(Self::sector_data(bytes, sector, s)?));
            }
        }
        let mut directory = Vec::new();
        for s in Self::chain(&fat, dir_start) {
            directory.extend_from_slice(Self::sector_data(bytes, sector, s)?);
        }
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
        let mut mini = Vec::new();
        if let Some(Some(root)) = entries.first() {
            for s in Self::chain(&fat, root.start) {
                mini.extend_from_slice(Self::sector_data(bytes, sector, s)?);
            }
        }
        let mut mini_fat = Vec::new();
        for s in Self::chain(&fat, mini_fat_start) {
            mini_fat.extend(words(Self::sector_data(bytes, sector, s)?));
        }
        Some(Compound { bytes, sector, mini_sector, cutoff, fat, mini_fat, mini, entries })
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

#[cfg(test)]
mod tests {
    use super::*;

    const END: u32 = 0xFFFF_FFFE;
    const NONE: u32 = 0xFFFF_FFFF;

    fn put(b: &mut [u8], at: usize, v: u32) {
        b[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }

    /// A header of 512-byte sectors, its table's sectors given, the directory at `dir`.
    fn header(fat: &[u32], dir: u32, difat: (u32, u32)) -> Vec<u8> {
        let mut h = vec![0u8; 512];
        h[..8].copy_from_slice(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]);
        h[30..32].copy_from_slice(&9u16.to_le_bytes());
        h[32..34].copy_from_slice(&6u16.to_le_bytes());
        put(&mut h, 48, dir);
        put(&mut h, 56, 4096);
        put(&mut h, 60, END);
        put(&mut h, 68, difat.0);
        put(&mut h, 72, difat.1);
        for i in 0..109 {
            put(&mut h, 76 + i * 4, fat.get(i).copied().unwrap_or(NONE));
        }
        h
    }

    fn entry(name: &str, kind: u8, child: u32, start: u32, size: u32) -> Vec<u8> {
        let mut e = vec![0u8; 128];
        let units: Vec<u16> = name.encode_utf16().collect();
        for (i, u) in units.iter().enumerate() {
            e[i * 2..i * 2 + 2].copy_from_slice(&u.to_le_bytes());
        }
        e[64..66].copy_from_slice(&((units.len() as u16 + 1) * 2).to_le_bytes());
        e[66] = kind;
        put(&mut e, 68, NONE);
        put(&mut e, 72, NONE);
        put(&mut e, 76, child);
        put(&mut e, 116, start);
        put(&mut e, 120, size);
        e
    }

    #[test]
    fn a_table_of_sectors_that_loops_on_itself_stays_the_size_of_the_file() {
        // One sector of the extended table, naming sector 0 127 times, then itself as the next,
        // said to be followed 2000 times.
        let mut bytes = header(&[], END, (0, 2000));
        let mut sector = vec![0u8; 512];
        put(&mut sector, 508, 0);
        bytes.extend(sector);
        let started = std::time::Instant::now();
        let c = Compound::open(&bytes).unwrap();
        assert!(c.fat.len() * 4 <= bytes.len(), "a table of {} entries from {} bytes", c.fat.len(), bytes.len());
        assert!(started.elapsed().as_secs() < 2);
    }

    #[test]
    fn a_stream_whose_sectors_loop_is_read_once_round() {
        // Sector 0 the table, 1 the directory, 2 the stream, which goes on to itself.
        let mut bytes = header(&[0], 1, (END, 0));
        let mut fat = vec![0u8; 512];
        for (k, v) in [0xFFFF_FFFD, END, 2].into_iter().chain(std::iter::repeat_n(NONE, 125)).enumerate() {
            put(&mut fat, k * 4, v);
        }
        bytes.extend(fat);
        let mut dir = Vec::new();
        dir.extend(entry("Root Entry", 5, 1, END, 0));
        dir.extend(entry("VectorData", 1, 2, 0, 0));
        dir.extend(entry("2dDataV2", 2, NONE, 2, 0x7FFF_FFFF));
        dir.resize(512, 0);
        bytes.extend(dir);
        bytes.extend(vec![7u8; 512]);
        let c = Compound::open(&bytes).unwrap();
        let s = c.stream("VectorData", "2dDataV2").unwrap();
        assert!(s.len() <= bytes.len(), "a stream of {} bytes from {} bytes", s.len(), bytes.len());
    }
}
