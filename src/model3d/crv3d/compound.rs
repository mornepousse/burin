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
        Some(bytes.get(from..(from + size).min(bytes.len())).unwrap_or(&[]))
    }

    /// Follows a chain of sectors, stopping at the end or at a loop in a damaged file.
    fn chain(fat: &[u32], start: u32) -> Vec<u32> {
        let mut out = Vec::new();
        let mut at = start;
        while at < FIRST_SECTOR_MARK && out.len() <= fat.len() {
            out.push(at);
            match fat.get(at as usize) {
                Some(next) => at = *next,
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
        for _ in 0..difat_count {
            let s = Self::sector_data(bytes, sector, difat_at)?;
            let words: Vec<u32> = s.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
            let (next, rest) = words.split_last()?;
            fat_sectors.extend_from_slice(rest);
            difat_at = *next;
        }
        let words = |s: &[u8]| s.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect::<Vec<u32>>();
        let mut fat = Vec::new();
        for s in fat_sectors.into_iter().filter(|s| *s < FIRST_SECTOR_MARK) {
            fat.extend(words(Self::sector_data(bytes, sector, s)?));
        }
        let mut directory = Vec::new();
        for s in Self::chain(&fat, dir_start) {
            directory.extend_from_slice(Self::sector_data(bytes, sector, s)?);
        }
        let mut entries = Vec::new();
        for e in directory.chunks_exact(128) {
            let len = u16_at(e, 64)? as usize;
            if !(2..=64).contains(&len) {
                entries.push(None);
                continue;
            }
            let name: Vec<u16> = e[..len - 2].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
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

    /// Looks for a name among the siblings under `node`, which are kept as a tree.
    fn find_among(&self, node: u32, name: &str, seen: &mut HashSet<u32>) -> Option<&Entry> {
        if !seen.insert(node) {
            return None;
        }
        let e = self.entries.get(node as usize)?.as_ref()?;
        if e.name == name {
            return Some(e);
        }
        self.find_among(e.left, name, seen).or_else(|| self.find_among(e.right, name, seen))
    }

    /// The contents of the stream at `folder/name`.
    pub(super) fn stream(&self, folder: &str, name: &str) -> Option<Vec<u8>> {
        let root = self.entries.first()?.as_ref()?;
        let dir = self.find_among(root.child, folder, &mut HashSet::new())?;
        if !matches!(dir.kind, 1 | 5) {
            return None;
        }
        let e = self.find_among(dir.child, name, &mut HashSet::new())?;
        let size = e.size as usize;
        let mut out = Vec::with_capacity(size);
        if e.size < self.cutoff {
            for s in Self::chain(&self.mini_fat, e.start) {
                let from = s as usize * self.mini_sector;
                out.extend_from_slice(self.mini.get(from..(from + self.mini_sector).min(self.mini.len())).unwrap_or(&[]));
            }
        } else {
            for s in Self::chain(&self.fat, e.start) {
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
