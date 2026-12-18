//! The drawing objects found in the vectors' stream.

use super::bytes::{u16_at, u32_at};
use std::collections::HashSet;

/// The marks objects may carry as their layer's, looked up at once however many there are.
type Layers = HashSet<[u8; 16]>;

/// A drawing object as the file records it: its own mark, then its layer's, then eight zeros.
pub(super) struct Object {
    pub(super) at: usize,
    pub(super) mark: [u8; 16],
    pub(super) layer: [u8; 16],
    /// How many objects follow that belong to this one, when it is a group.
    pub(super) children: Option<usize>,
}

/// The place an object's record starts, given where its class is named or referred to.
fn record_after(d: &[u8], at: usize) -> Option<usize> {
    if d.get(at..at + 4)? == [0xFF, 0xFF, 1, 0] {
        let len = u16_at(d, at + 4)? as usize;
        return Some(at + 6 + len);
    }
    (u16_at(d, at)? & 0x8000 != 0).then_some(at + 2)
}

fn is_object(d: &[u8], at: usize, layers: &Layers) -> bool {
    matches!(u32_at(d, at), Some(7 | 8))
        && d.get(at + 36..at + 44) == Some(&[0u8; 8][..])
        && d.get(at + 20..at + 36).and_then(|m| <[u8; 16]>::try_from(m).ok()).is_some_and(|m| layers.contains(&m))
}

/// A head written for a shape kept in a group: where the layer's mark goes there is
/// another mark, no layer's (the 60 plate's two groups of 12 holes all carry the same one), and
/// the usual numbers follow (0x82, 0x2a). The record's class tag comes just before. Taken only
/// right after a group's count (`find_objects`).
fn in_group_head(d: &[u8], at: usize) -> bool {
    at >= 2
        && u16_at(d, at - 2).is_some_and(|t| t & 0x8000 != 0 && t != 0xFFFF)
        && u32_at(d, at + 44) == Some(0x82)
        && u32_at(d, at + 48) == Some(0x2a)
}

/// Every drawing object in the stream. A group is told by another object starting right after its head.
pub(super) fn find_objects(d: &[u8], layers: &[[u8; 16]]) -> Vec<Object> {
    // A group's first shape may carry, where the layer's mark goes, a mark that is no layer's
    // (`in_group_head`): those marks count as layers too, then everything is read again.
    let layers: Layers = layers.iter().copied().collect();
    let mut extra = Layers::new();
    for o in objects_with(d, &layers) {
        let Some(after) = group_count_at(d, o.at) else { continue };
        let Some(r) = record_after(d, after.1) else { continue };
        if !is_object(d, r, &layers)
            && matches!(u32_at(d, r), Some(7 | 8))
            && d.get(r + 36..r + 44) == Some(&[0u8; 8][..])
            && in_group_head(d, r)
        {
            if let Some(m) = d.get(r + 20..r + 36).and_then(|m| <[u8; 16]>::try_from(m).ok()) {
                extra.insert(m);
            }
        }
    }
    if extra.is_empty() {
        return objects_with(d, &layers);
    }
    let all: Layers = layers.into_iter().chain(extra).collect();
    objects_with(d, &all)
}

fn objects_with(d: &[u8], layers: &Layers) -> Vec<Object> {
    let mut out = Vec::new();
    let mut at = 0;
    while at + 44 <= d.len() {
        if !is_object(d, at, layers) {
            at += 1;
            continue;
        }
        let mark: [u8; 16] = d[at + 4..at + 20].try_into().unwrap_or([0; 16]);
        // Newer records have a version string with an identifier before the count.
        let count = group_count_at(d, at);
        let children = count.filter(|(_, next)| record_after(d, *next).is_some_and(|r| is_object(d, r, layers))).map(|(n, _)| n);
        let layer: [u8; 16] = d[at + 20..at + 36].try_into().unwrap_or([0; 16]);
        out.push(Object { at, mark, layer, children });
        at += 44;
    }
    out
}

/// Where a group head at `at` gives its count of shapes, and where they start.
fn group_count_at(d: &[u8], at: usize) -> Option<(usize, usize)> {
    let after_head = if u32_at(d, at) == Some(8) {
        let marker = b"Vectric__Version";
        let window = &d[at + 44..(at + 340).min(d.len())];
        window.windows(marker.len()).position(|w| w == marker).map(|p| at + 44 + p + marker.len() + 8 + 36 + 4)
    } else {
        Some(at + 90 + 4)
    };
    after_head.and_then(|p| Some((u32_at(d, p)? as usize, p + 4))).filter(|(n, _)| (1..1_000_000).contains(n))
}
