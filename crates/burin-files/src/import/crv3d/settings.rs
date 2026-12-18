//! The named values written among a toolpath's or a document's settings.

use super::bytes::{f64_at, text_at, u32_at};

/// A named value among a toolpath's settings.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Setting {
    Number(f64),
    Whole(u32),
    Flag(bool),
    Text(String),
}

/// The settings written after a toolpath's moves: a name, a type, then a value.
pub(super) fn read_settings(d: &[u8]) -> Vec<(String, Setting)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 4 < d.len() {
        if let Some((name, after)) = name_at(d, i) {
            {
                let value = match u32_at(d, after) {
                    Some(0) => f64_at(d, after + 4).map(|v| (Setting::Number(v), after + 12)),
                    Some(1) => u32_at(d, after + 4).map(|v| (Setting::Whole(v), after + 8)),
                    Some(2) => d.get(after + 4).map(|v| (Setting::Flag(*v != 0), after + 5)),
                    Some(3) => text_at(d, after + 4).map(|(t, e)| (Setting::Text(t), e)),
                    _ => None,
                };
                if let Some((v, e)) = value {
                    out.push((name, v));
                    i = e;
                    continue;
                }
            }
        }
        i += 1;
    }
    out
}

/// A setting's name at `at`: a short text, its length in one byte, of letters, digits and `_`.
/// A long text is no name: it isn't decoded only to be refused, which would make a stream of
/// long texts one inside another take time with the square of its length.
fn name_at(d: &[u8], at: usize) -> Option<(String, usize)> {
    if *d.get(at.checked_add(3)?)? == 0xFF {
        return None;
    }
    let (name, after) = text_at(d, at)?;
    (!name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')).then_some((name, after))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_texts_one_inside_another_are_passed_over_quickly() {
        // Texts of two-byte lengths, each reaching to the end: every one was decoded, then refused.
        let size = 300_000;
        let mut d = Vec::with_capacity(size);
        while d.len() + 6 < size {
            let units = ((size - d.len() - 6) / 2).min(0xFFFE) as u16;
            d.extend_from_slice(&[0xFF, 0xFE, 0xFF, 0xFF]);
            d.extend_from_slice(&units.to_le_bytes());
        }
        d.resize(size, b'a');
        let started = std::time::Instant::now();
        assert!(read_settings(&d).is_empty());
        assert!(started.elapsed().as_secs() < 2, "{:?}", started.elapsed());
    }
}
