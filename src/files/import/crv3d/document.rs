//! What the document keeps beside its drawing: notes, guide lines, the snap grid, the model's look.

use super::bytes::{f64_at, text_at, u16_at, u32_at};
use super::settings::{read_settings, Setting};
use crate::geometry::geom::P;

/// A guide line as the file keeps it (version 2): a
/// point it goes through, its direction, its angle in degrees, and its kind (1 up and down, 2
/// across, in the user's files).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SavedGuide {
    pub point: P,
    pub direction: P,
    pub(super) angle: f64,
    pub kind: u32,
}

/// The snap grid as the file keeps it (`vcSnapGrid`, version 1):
/// shown (a byte), snapping (a byte), then the spacing (8 bytes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SavedGrid {
    pub visible: bool,
    pub snap: bool,
    pub spacing: f64,
}

/// The job's notes, among the document's settings.
pub(super) fn read_notes(document: &[u8]) -> String {
    read_settings(document)
        .into_iter()
        .find_map(|(n, v)| match v {
            Setting::Text(t) if n == "Notes" => Some(t),
            _ => None,
        })
        .unwrap_or_default()
}

pub(super) fn read_snap_grid(d: &[u8]) -> Option<SavedGrid> {
    let name = b"vcSnapGrid";
    let at = d.windows(name.len()).position(|w| w == name)? + name.len();
    if u32_at(d, at)? > 1 {
        return None;
    }
    let spacing = f64_at(d, at + 6)?;
    Some(SavedGrid {
        visible: *d.get(at + 4)? != 0,
        snap: *d.get(at + 5)? != 0,
        spacing: if spacing.is_finite() && spacing > 0.0 { spacing } else { 0.0 },
    })
}

/// The look the model is shown with. The model's data (`ModelObjects/ObjectData`) starts with its
/// manager, then its first level:
/// in the user's files the level's name ("Niveau 1") is followed by the look's name, indented by
/// three spaces ("   MDF"), or by nothing at all.
pub(super) fn read_look(d: &[u8]) -> Option<String> {
    let guid = |t: &str| t.len() == 36 && t.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    let mut texts = Vec::new();
    let mut i = 0;
    while i + 4 < d.len() && texts.len() < 4 {
        match text_at(d, i) {
            Some((t, end)) => {
                if !t.is_empty() && !guid(&t) {
                    texts.push(t);
                }
                i = end;
            }
            None => i += 1,
        }
    }
    texts.get(1).filter(|t| t.starts_with(' ')).map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}

/// The guide lines in the document's data. The manager (`vcGuideLineManager`,
/// version 1) writes whether they're shown, how many there are, then each as an object: the
/// first with its class name, the others with a reference to it. Each guide (version 2 or less)
/// is its point and direction (two numbers each), its angle, its kind, from version 2 a flag,
/// then a 16-byte mark.
pub(super) fn read_guides(d: &[u8]) -> (bool, Vec<SavedGuide>) {
    let name = b"vcGuideLineManager";
    let Some(at) = d.windows(name.len()).position(|w| w == name) else { return (true, Vec::new()) };
    let mut i = at + name.len();
    let Some(version) = u32_at(d, i) else { return (true, Vec::new()) };
    if version > 1 {
        return (true, Vec::new());
    }
    let shown = d.get(i + 4).is_none_or(|b| *b != 0);
    let Some(count) = u32_at(d, i + 5) else { return (shown, Vec::new()) };
    i += 9;
    let mut out = Vec::new();
    for _ in 0..count.min(10_000) {
        // A new class: 0xFFFF, its schema, its name's length and name. A known one: a tag with the top bit.
        match u16_at(d, i) {
            Some(0xFFFF) => {
                let Some(len) = u16_at(d, i + 4) else { break };
                i += 6 + len as usize;
            }
            Some(tag) if tag & 0x8000 != 0 => i += 2,
            _ => break,
        }
        let Some(v) = u32_at(d, i) else { break };
        if v > 2 {
            break;
        }
        let (Some(px), Some(py), Some(dx), Some(dy), Some(angle), Some(kind)) =
            (f64_at(d, i + 4), f64_at(d, i + 12), f64_at(d, i + 20), f64_at(d, i + 28), f64_at(d, i + 36), u32_at(d, i + 44))
        else {
            break;
        };
        i += 48 + if v > 1 { 1 + 16 } else { 0 };
        out.push(SavedGuide { point: [px, py], direction: [dx, dy], angle, kind });
    }
    (shown, out)
}
