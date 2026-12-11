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
        if let Some((name, after)) = text_at(d, i) {
            let plain = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            if plain {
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
