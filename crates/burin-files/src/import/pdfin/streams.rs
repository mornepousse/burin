//! A PDF stream's bytes, its filters undone: Flate, LZW, run lengths, hexadecimal and ASCII85.

use super::objects::{after_key, Object};
use crate::import::budget_local::Budget;

/// The most a stream may take after any of its filters, in bytes: past it the file is damaged or
/// made to fill the memory.
#[cfg(not(test))]
const MOST_UNPACKED: usize = 300_000_000;
/// Smaller in tests, so a hostile file reaches it quickly.
#[cfg(test)]
const MOST_UNPACKED: usize = 1_000_000;
/// What all the streams of a file may unpack to together, in bytes, what each filter of a chain
/// gives counted. Less in the web version, whose memory is a few gigabytes at best.
#[cfg(all(not(test), not(target_arch = "wasm32")))]
pub(super) const UNPACKED_BYTES_BUDGET: usize = 600_000_000;
#[cfg(all(not(test), target_arch = "wasm32"))]
pub(super) const UNPACKED_BYTES_BUDGET: usize = 200_000_000;
#[cfg(test)]
pub(super) const UNPACKED_BYTES_BUDGET: usize = 3_000_000;
/// LZW's codes past the 256 plain bytes: one empties its table, one ends the stream.
const LZW_CLEAR: usize = 256;
const LZW_END: usize = 257;
/// The most entries of LZW's table.
const LZW_MOST: usize = 4096;

/// A stream's bytes, its filters undone in order (a single name or an array). What can be read of
/// a damaged one; nothing of one with a filter that isn't known, as pictures have. What each
/// filter gives is taken from `budget` (the whole file's); nothing either of a stream that would
/// grow past its limit or past what is left of the budget.
pub(super) fn stream_data(bytes: &[u8], o: &Object, budget: &mut Budget) -> Option<Vec<u8>> {
    let (from, to) = o.stream?;
    let mut data = bytes.get(from..to)?.to_vec();
    for filter in filters(&o.text) {
        // Each filter stops a little past this, so a stream made to grow is given up early.
        let most = MOST_UNPACKED.min(budget.left());
        data = match filter.as_str() {
            "FlateDecode" | "Fl" => inflated(&data, most)?,
            "LZWDecode" | "LZW" => lzw_decoded(&data, most),
            "RunLengthDecode" | "RL" => runs_decoded(&data, most),
            "ASCIIHexDecode" | "AHx" => hex_decoded(&data),
            "ASCII85Decode" | "A85" => a85_decoded(&data, most)?,
            _ => return None,
        };
        if data.len() > MOST_UNPACKED || !budget.take(data.len()) {
            return None;
        }
    }
    Some(data)
}

/// Flate undone: all of it, or what comes before the damage; no more than one byte past `most`.
fn inflated(data: &[u8], most: usize) -> Option<Vec<u8>> {
    let kept = |r: Result<Vec<u8>, miniz_oxide::inflate::DecompressError>| r.unwrap_or_else(|e| e.output);
    let limit = most.saturating_add(1);
    let first = kept(miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(data, limit));
    if !first.is_empty() {
        return Some(first);
    }
    let bare = kept(miniz_oxide::inflate::decompress_to_vec_with_limit(data, limit));
    (!bare.is_empty()).then_some(bare)
}

/// LZW undone, as the files of the 1990s are packed; stopped once past `most` bytes.
fn lzw_decoded(data: &[u8], most: usize) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    // Each entry is a stretch of what is already out: from where, how long.
    let mut table: Vec<(usize, usize)> = Vec::new();
    let mut before: Option<(usize, usize)> = None;
    let (mut held, mut bits) = (0u32, 0u32);
    let mut bytes = data.iter();
    loop {
        // The width grows one code early.
        let width = match table.len() + 258 {
            n if n < 511 => 9,
            n if n < 1023 => 10,
            n if n < 2047 => 11,
            _ => 12,
        };
        while bits < width {
            let Some(b) = bytes.next() else { return out };
            held = held << 8 | *b as u32;
            bits += 8;
        }
        bits -= width;
        let code = (held >> bits) as usize & ((1 << width) - 1);
        held &= (1 << bits) - 1;
        if code == LZW_END || out.len() > most {
            return out;
        }
        if code == LZW_CLEAR {
            table.clear();
            before = None;
            continue;
        }
        let start = out.len();
        if code < 256 {
            out.push(code as u8);
        } else {
            let (from, len) = match (table.get(code - 258), before) {
                (Some(e), _) => *e,
                // The entry about to be made: what came before, and its first byte again.
                (None, Some((from, len))) if code - 258 == table.len() => (from, len + 1),
                _ => return out,
            };
            for k in from..from + len {
                out.push(out[k]);
            }
        }
        if let Some((from, len)) = before {
            if table.len() + 258 < LZW_MOST {
                table.push((from, len + 1));
            }
        }
        before = Some((start, out.len() - start));
    }
}

/// Run lengths undone: a count under 128 copies that many bytes and one, one over repeats the
/// next. Stopped once past `most` bytes.
fn runs_decoded(data: &[u8], most: usize) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(&n) = data.get(i).filter(|n| **n != 128 && out.len() <= most) {
        let n = n as usize;
        if n < 128 {
            out.extend_from_slice(data.get(i + 1..i + 2 + n).unwrap_or(&[]));
            i += n + 2;
        } else {
            out.extend(std::iter::repeat_n(data.get(i + 1).copied().unwrap_or(0), 257 - n));
            i += 2;
        }
    }
    out
}

/// The names given as a stream's /Filter, in order.
fn filters(text: &[u8]) -> Vec<String> {
    let Some(rest) = after_key(text, b"/Filter") else { return Vec::new() };
    let rest = &rest[rest.iter().take_while(|c| c.is_ascii_whitespace()).count()..];
    let part = if rest.starts_with(b"[") {
        &rest[1..rest.iter().position(|c| *c == b']').unwrap_or(rest.len())]
    } else {
        &rest[..rest.iter().skip(1).position(|c| c.is_ascii_whitespace() || matches!(c, b'/' | b'>')).map_or(rest.len(), |p| p + 1)]
    };
    String::from_utf8_lossy(part).split('/').map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).collect()
}

pub(super) fn hex_decoded(data: &[u8]) -> Vec<u8> {
    let digits: Vec<u8> = data.iter().take_while(|c| **c != b'>').filter_map(|c| (*c as char).to_digit(16).map(|d| d as u8)).collect();
    digits.chunks(2).map(|p| p[0] << 4 | p.get(1).copied().unwrap_or(0)).collect()
}

/// ASCII85 undone; stopped once past `most` bytes (a `z` alone gives four).
pub(super) fn a85_decoded(data: &[u8], most: usize) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut group: Vec<u32> = Vec::with_capacity(5);
    let body = data.strip_prefix(b"<~").unwrap_or(data);
    for &c in body {
        if out.len() > most {
            break;
        }
        match c {
            b'~' => break,
            b'z' if group.is_empty() => out.extend_from_slice(&[0; 4]),
            b'!'..=b'u' => {
                group.push((c - b'!') as u32);
                if group.len() == 5 {
                    let v = group.iter().fold(0u64, |a, d| a * 85 + *d as u64);
                    out.extend_from_slice(&(v as u32).to_be_bytes());
                    group.clear();
                }
            }
            _ => {}
        }
    }
    if !group.is_empty() {
        let n = group.len();
        while group.len() < 5 {
            group.push(84);
        }
        let v = group.iter().fold(0u64, |a, d| a * 85 + *d as u64);
        out.extend_from_slice(&(v as u32).to_be_bytes()[..n - 1]);
    }
    Some(out)
}
