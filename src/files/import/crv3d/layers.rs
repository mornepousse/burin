//! The drawing's layers, and which of them hold something.

use crate::geometry::geom::Path;

/// A layer as the file has it.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerInfo {
    pub name: String,
    pub color: [u8; 3],
}

/// A layer as the drawing has it: where it is written, its mark, its name and colour.
pub(super) type FoundLayer = (usize, [u8; 16], LayerInfo);

/// The layers that hold something, in the order they were first used, and where each of the
/// drawing's layers went among them (`usize::MAX` for one left behind).
pub(super) struct UsedLayers {
    pub(super) layers: Vec<LayerInfo>,
    pub(super) map: Vec<usize>,
}

/// Only the layers that hold something; the file always has one for toolpath previews. Each
/// shape's layer becomes its place among those kept.
pub(super) fn used_layers(found: &[FoundLayer], shapes: &mut [(usize, Path)]) -> UsedLayers {
    let mut layers = Vec::new();
    let mut map = vec![usize::MAX; found.len().max(1)];
    for (layer, _) in shapes {
        if map[*layer] == usize::MAX {
            map[*layer] = layers.len();
            layers.push(
                found
                    .get(*layer)
                    .map_or_else(|| LayerInfo { name: crate::base::i18n::tr("Layer 1").into(), color: [0, 0, 0] }, |f| f.2.clone()),
            );
        }
        *layer = map[*layer];
    }
    UsedLayers { layers, map }
}

/// Finds the layers: each one's place in the stream, its mark, its name and colour.
pub(super) fn read_layers(d: &[u8]) -> Vec<(usize, [u8; 16], LayerInfo)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 24 < d.len() {
        // A small version number, 16 bytes of mark, then a name.
        if d[i] != 0 && d[i] < 10 && d[i + 1..i + 4] == [0, 0, 0] && d[i + 20..i + 23] == [0xFF, 0xFE, 0xFF] {
            let len = d[i + 23] as usize;
            let from = i + 24;
            if let Some(raw) = d.get(from..from + len * 2) {
                let units: Vec<u16> = raw.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
                let name = String::from_utf16_lossy(&units);
                let after = from + len * 2;
                // Not a text's setting: its name starts with `_` (`_txtblkIsOnCurve`...) and the 16
                // bytes before it hold a string, not a mark. Taken for layers, those put the
                // shapes after them on layers of no name and a colour made of stray bytes (a big
                // job of the person's had 16 of them among its dimensions).
                let setting = name.starts_with('_') || d[i + 4..i + 20].windows(3).any(|w| w == [0xFF, 0xFE, 0xFF]);
                if let (Some(c), false) = (d.get(after..after + 3), setting) {
                    let mut mark = [0u8; 16];
                    mark.copy_from_slice(&d[i + 4..i + 20]);
                    out.push((i, mark, LayerInfo { name, color: [c[0], c[1], c[2]] }));
                    i = after;
                    continue;
                }
            }
        }
        i += 1;
    }
    out
}
