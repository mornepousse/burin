//! A PDF stream's bytes, its filters undone: Flate, hexadecimal and ASCII85.

use super::objects::{after_key, Object};

/// A stream's bytes, its filters undone in order (a single name or an array): Flate, hexadecimal
/// and ASCII85, as drawing exports write them. A stream with any other filter isn't read.
pub(super) fn stream_data(bytes: &[u8], o: &Object) -> Option<Vec<u8>> {
    let (from, to) = o.stream?;
    let raw = bytes.get(from..to)?;
    let raw = raw.strip_suffix(b"\r\n").or_else(|| raw.strip_suffix(b"\n")).unwrap_or(raw);
    let mut data = raw.to_vec();
    for filter in filters(&o.text) {
        data = match filter.as_str() {
            "FlateDecode" | "Fl" => {
                miniz_oxide::inflate::decompress_to_vec_zlib(&data).ok().or_else(|| miniz_oxide::inflate::decompress_to_vec(&data).ok())?
            }
            "ASCIIHexDecode" | "AHx" => hex_decoded(&data),
            "ASCII85Decode" | "A85" => a85_decoded(&data)?,
            _ => return None,
        };
    }
    Some(data)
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

pub(super) fn a85_decoded(data: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut group: Vec<u32> = Vec::with_capacity(5);
    let body = data.strip_prefix(b"<~").unwrap_or(data);
    for &c in body {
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
