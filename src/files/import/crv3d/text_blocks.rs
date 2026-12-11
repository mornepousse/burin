//! Text blocks found in the stream and read as their letters' outlines.

use super::bytes::{f64_at, u16_at, u32_at};
use super::outline::outline_at;
use super::text_layout::TextLayout;
use crate::geometry::geom::Path;

/// One text block: its own mark, its layer's mark, its letters' outlines, and where it starts.
type TextBlock = ([u8; 16], [u8; 16], Vec<Path>, usize);

/// Where each text block starts, as `text_blocks` reads it (the class name's position; the
/// record's header 8 bytes on). The archive names a class only the first time it
/// writes one; every later text block is brought in by the class's number instead (`0x8000` and
/// the number), so those are found by their header (version 7 or 8, two marks, eight zeros,
/// 0x82, 0x2a) followed by the block's own settings (`_txtAL_Version`) before any other record.
/// A job of the person's with four texts named the class once: three of them were missing.
pub(super) fn text_block_starts(d: &[u8]) -> Vec<usize> {
    let tag = b"txtBlock";
    let mut starts: Vec<usize> = d.windows(tag.len()).enumerate().filter(|(_, w)| *w == tag.as_slice()).map(|(i, _)| i).collect();
    let settings: Vec<u8> = "_txtAL_Version".encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    let mut seen = 0;
    while let Some(found) = d.get(seen..).and_then(|rest| rest.windows(settings.len()).position(|w| w == settings.as_slice())) {
        let at = seen + found;
        seen = at + settings.len();
        // A block named in full already has its start.
        if starts.iter().any(|&t| t < at && at - t < 400) {
            continue;
        }
        // The nearest header before it, within a record's head.
        let head = (at.saturating_sub(400)..at.saturating_sub(44)).rev().find(|&a| {
            matches!(u32_at(d, a), Some(7 | 8))
                && d.get(a + 36..a + 44) == Some(&[0u8; 8][..])
                && u32_at(d, a + 44) == Some(0x82)
                && u32_at(d, a + 48) == Some(0x2a)
                && a >= 2
                && u16_at(d, a - 2).is_some_and(|v| v & 0x8000 != 0)
        });
        if let Some(a) = head {
            let t = a - 8;
            if !starts.contains(&t) {
                starts.push(t);
            }
        }
    }
    starts.sort_unstable();
    starts
}

/// The letters of each text block (`txtBlock`), placed where the job's moves put them, with the
/// block's own mark and its layer's mark. The block holds lines (version
/// 1, its words, then the font and sizes, no position), lines words (version 1, letters), words
/// letters (`txtChar`, version 4): the character, the font, the letter's
/// advance, its outlines centred on 0, then where its middle stands past the pen,
/// a value that isn't a shift along the line (applied that way it breaks the spacing of
/// the 18-line text job), the font size three times, its width and 1.0. The pen moves on
/// by each advance along the base line (`txtBaseCurve`), the first letter's left edge at its
/// start: on the person's test the line is exactly as long as the letters reach. The base line is
/// the first line's; the others go down `LINE_PITCH` times the font size apart. The whole block then goes through the 2 × 3 matrix written after the
/// base line.
pub(super) fn text_blocks(d: &[u8]) -> Vec<TextBlock> {
    let starts = text_block_starts(d);
    starts.iter().enumerate().filter_map(|(k, &t)| text_block(d, t, starts.get(k + 1).copied().unwrap_or(d.len()))).collect()
}

/// The text block written from `t` up to `end`; none when its lines, its base line or its
/// letters' outlines can't be found.
fn text_block(d: &[u8], t: usize, end: usize) -> Option<TextBlock> {
    let (mark, layer) = (d.get(t + 12..t + 28)?, d.get(t + 28..t + 44)?);
    // Both were taken 16 bytes long just above.
    let (mark, layer): ([u8; 16], [u8; 16]) = (mark.try_into().unwrap(), layer.try_into().unwrap());
    let line_starts = text_line_starts(d, t, end);
    if line_starts.is_empty() {
        return None;
    }
    let (base_tag, base, m) = text_base_line(d, t, end)?;
    if base.pts.len() < 2 {
        return None;
    }
    let letters = text_letters(d, t, base_tag);
    let mut layout = TextLayout::new(&base, &m, text_justify(d, t, end));
    for (i, &(from, adv)) in letters.iter().enumerate() {
        let in_line = line_starts.partition_point(|l| *l < from).saturating_sub(1);
        if in_line != layout.line {
            layout.new_line(in_line);
        }
        let to = letters.get(i + 1).map_or(base_tag, |l| l.0);
        let (outlines, last) = letter_outlines(d, from, to);
        if !outlines.is_empty() {
            layout.put(d, outlines, last);
        }
        layout.s += adv;
    }
    layout.end_line();
    (!layout.paths.is_empty()).then_some((mark, layer, layout.paths, t))
}

/// How long the archive's class tag at `at` is, when it brings in the class `name`: named in
/// full (`0xFFFF`, a version, the name's length, the name) or by the class's number.
fn class_tag_len(d: &[u8], at: usize, name: &[u8]) -> Option<usize> {
    let t = u16_at(d, at)?;
    if t == 0xFFFF {
        (u16_at(d, at + 4)? as usize == name.len() && d.get(at + 6..at + 6 + name.len())? == name).then_some(6 + name.len())
    } else {
        (t & 0x8000 != 0).then_some(2)
    }
}

/// Where each line of the block starts: a line's version 1 and word count, then its first word's
/// tag, version 1 and letter count, then the first letter's tag and version 4.
fn text_line_starts(d: &[u8], t: usize, end: usize) -> Vec<usize> {
    (t..end.saturating_sub(40))
        .filter(|&p| {
            u32_at(d, p) == Some(1)
                && u32_at(d, p + 4).is_some_and(|n| (1..=1000).contains(&n))
                && class_tag_len(d, p + 8, b"txtWord").is_some_and(|w| {
                    let q = p + 8 + w;
                    u32_at(d, q) == Some(1)
                        && u32_at(d, q + 4).is_some_and(|n| (1..=1000).contains(&n))
                        && class_tag_len(d, q + 8, b"txtChar").is_some_and(|c| u32_at(d, q + 8 + c) == Some(4))
                })
        })
        .collect()
}

/// The block's base line: where its tag is, the line, and the 2 × 3 matrix written after it. It
/// is named the first time, afterwards brought in by its class's number.
fn text_base_line(d: &[u8], t: usize, end: usize) -> Option<(usize, Path, Vec<f64>)> {
    let region = &d[t..end];
    let find = |name: &[u8]| region.windows(name.len()).position(|w| w == name).map(|p| p + t);
    let matrix = |e: usize| -> Option<Vec<f64>> {
        let m: Vec<f64> = (0..6).filter_map(|i| f64_at(d, e + 31 + 8 * i)).collect();
        (m.len() == 6 && f64_at(d, e + 95) == Some(1.0)).then_some(m)
    };
    let named = find(b"txtBaseCurve").and_then(|b| {
        let (base, e) = (b + 12..(b + 80).min(end)).find_map(|p| outline_at(d, p))?;
        Some((b, base, matrix(e)?))
    });
    named.or_else(|| {
        (t + 44..end.saturating_sub(100)).find_map(|p| {
            if !u16_at(d, p).is_some_and(|v| v & 0x8000 != 0 && v != 0xFFFF) {
                return None;
            }
            let (base, e) = (p + 2..(p + 70).min(end)).find_map(|q| outline_at(d, q))?;
            (base.pts.len() >= 2).then_some(())?;
            Some((p, base, matrix(e)?))
        })
    })
}

/// The block's letters, in order: where each one's outlines start, and its advance.
fn text_letters(d: &[u8], t: usize, base_tag: usize) -> Vec<(usize, f64)> {
    let mut letters: Vec<(usize, f64)> = Vec::new();
    let mut q = t;
    while q + 12 < base_tag {
        let header = u32_at(d, q) == Some(4)
            && d[q + 8..q + 11] == [0xff, 0xfe, 0xff]
            && u32_at(d, q + 4).is_some_and(|c| (1..0x11_0000).contains(&c));
        let tagged = q >= 7 && (&d[q - 7..q] == b"txtChar" || u16_at(d, q - 2).is_some_and(|v| v & 0x8000 != 0));
        let n = d[q + 11] as usize;
        if header && tagged && n < 255 {
            if let Some(adv) = f64_at(d, q + 12 + 2 * n).filter(|v| v.is_finite() && (0.0..1e4).contains(v)) {
                letters.push((q + 20 + 2 * n, adv));
                q += 20 + 2 * n;
                continue;
            }
        }
        q += 1;
    }
    letters
}

/// How the block's lines sit along the base line (`_txtAL_text_justify`): 0 from its start
/// (the person's test, exact), 2 in its middle (a word on one of the person's plates: 3.81 each
/// side against 3.82 in its saved moves), 1 against its end (estimated).
fn text_justify(d: &[u8], t: usize, end: usize) -> u32 {
    let name: Vec<u8> = "_txtAL_text_justify".encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    d[t..end]
        .windows(name.len())
        .position(|w| w == name.as_slice())
        .and_then(|p| {
            let at = t + p + name.len();
            (u32_at(d, at) == Some(1)).then(|| u32_at(d, at + 4)).flatten()
        })
        .unwrap_or(0)
}

/// A letter's outlines, written from `from` and before `to`, and where the last one ends.
fn letter_outlines(d: &[u8], from: usize, to: usize) -> (Vec<Path>, usize) {
    let mut outlines = Vec::new();
    let mut p = from;
    let mut last = from;
    while p + 40 < to {
        match outline_at(d, p) {
            Some((path, e)) if e <= to => {
                outlines.push(path);
                p = e;
                last = e;
            }
            _ => p += 1,
        }
    }
    (outlines, last)
}
