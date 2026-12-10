//! The faces of a font: what a font's file says of them, and the one nearest a style.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// One face of a font on the computer.
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub path: PathBuf,
    pub index: u32,
    pub(super) bold: bool,
    pub(in crate::fonts) italic: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Family {
    pub name: String,
    pub(in crate::fonts) faces: Vec<Face>,
}

/// The face of a family nearest the style asked for, and whether italic still has to be made by leaning it.
pub fn pick_face(family: &Family, bold: bool, italic: bool) -> Option<(Face, bool)> {
    let score = |f: &Face| u8::from(f.bold == bold) * 2 + u8::from(f.italic == italic);
    let face = family.faces.iter().max_by_key(|f| score(f))?;
    Some((face.clone(), italic && !face.italic))
}

/// The family name and style of each face in a font file, from its `name`, `OS/2` and `head` tables only:
/// a few kilobytes even of a big file.
pub(super) fn read_faces(file: &Path) -> Vec<(String, Face)> {
    std::fs::File::open(file).map_or_else(|_| Vec::new(), |f| faces_in(f, file))
}

/// The same from a font's bytes, kept in `file`.
pub(super) fn faces_in(mut f: impl Read + Seek, file: &Path) -> Vec<(String, Face)> {
    let mut at = |offset: u64, len: usize| -> Option<Vec<u8>> {
        f.seek(SeekFrom::Start(offset)).ok()?;
        let mut buf = vec![0; len];
        f.read_exact(&mut buf).ok()?;
        Some(buf)
    };
    let be16 = |b: &[u8], i: usize| u16::from_be_bytes([b[i], b[i + 1]]);
    let be32 = |b: &[u8], i: usize| u32::from_be_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    let Some(head) = at(0, 12) else { return Vec::new() };
    let starts: Vec<u32> = if &head[0..4] == b"ttcf" {
        let count = be32(&head, 8).min(64) as usize;
        let Some(list) = at(12, count * 4) else { return Vec::new() };
        (0..count).map(|i| be32(&list, i * 4)).collect()
    } else {
        vec![0]
    };
    let mut out = Vec::new();
    for (index, start) in starts.into_iter().enumerate() {
        let Some(dir) = at(start as u64, 12) else { continue };
        let tables = be16(&dir, 4).min(100) as usize;
        let Some(records) = at(start as u64 + 12, tables * 16) else { continue };
        let find = |tag: &[u8; 4]| {
            (0..tables).map(|i| &records[i * 16..i * 16 + 16]).find(|r| &r[0..4] == tag).map(|r| (be32(r, 8) as u64, be32(r, 12) as usize))
        };
        let Some((name_at, name_len)) = find(b"name") else { continue };
        let Some(names) = at(name_at, name_len.min(1 << 20)) else { continue };
        let Some(family) = family_name(&names) else { continue };
        let (mut bold, mut italic) = (false, false);
        if let Some(os2) = find(b"OS/2").and_then(|(o, l)| at(o, l.min(100))).filter(|b| b.len() >= 64) {
            let selection = be16(&os2, 62);
            italic = selection & 1 != 0;
            bold = selection & 0x20 != 0;
        } else if let Some(h) = find(b"head").and_then(|(o, l)| at(o, l.min(54))).filter(|b| b.len() >= 46) {
            let style = be16(&h, 44);
            bold = style & 1 != 0;
            italic = style & 2 != 0;
        }
        out.push((family, Face { path: file.to_path_buf(), index: index as u32, bold, italic }));
    }
    out
}

/// The typographic family name (16), or the plain one (1), preferring the Windows English entry.
fn family_name(table: &[u8]) -> Option<String> {
    let be16 = |i: usize| table.get(i..i + 2).map(|b| u16::from_be_bytes([b[0], b[1]]));
    let count = be16(2)? as usize;
    let strings = be16(4)? as usize;
    let mut best: Option<(u32, String)> = None;
    for i in 0..count {
        let r = 6 + i * 12;
        let (platform, encoding, language, id, len, off) =
            (be16(r)?, be16(r + 2)?, be16(r + 4)?, be16(r + 6)?, be16(r + 8)? as usize, be16(r + 10)? as usize);
        if id != 1 && id != 16 {
            continue;
        }
        let bytes = table.get(strings + off..strings + off + len)?;
        let text = match (platform, encoding) {
            (3, 1) | (3, 10) | (0, _) => {
                String::from_utf16_lossy(&bytes.as_chunks::<2>().0.iter().map(|c| u16::from_be_bytes(*c)).collect::<Vec<_>>())
            }
            (1, 0) => bytes.iter().map(|&b| b as char).collect(),
            _ => continue,
        };
        // Typographic names first, then Windows, then American English.
        let rank = u32::from(id == 16) * 4 + u32::from(platform == 3) * 2 + u32::from(language == 0x409 || platform == 0);
        if !text.trim().is_empty() && best.as_ref().is_none_or(|(r, _)| rank > *r) {
            best = Some((rank, text.trim().to_string()));
        }
    }
    best.map(|(_, t)| t)
}
