//! The drawing's stream read as shapes: outlines, texts, and the shapes toolpaths name.

use super::layers::{FoundLayer, LayerInfo, UsedLayers};
use super::objects::Object;
use super::outline::{contour_body, outline_at, outline_spans_at, tabs_after};
use super::text_blocks::text_blocks;
use burin_geometry::geom::{Path, P};
use std::collections::{BTreeSet, HashMap, HashSet};

/// The shapes read so far, each with its layer, and its mark and tabs at the same place in theirs.
#[derive(Default)]
pub(super) struct Drawn {
    pub(super) shapes: Vec<(usize, Path)>,
    pub(super) marks: Vec<[u8; 16]>,
    pub(super) tabs: Vec<Vec<P>>,
}

/// The drawing's stream, with the layers and the objects found in it, each layer's and object's
/// mark leading to the first of them that has it.
pub(super) struct Sheet<'a> {
    d: &'a [u8],
    found: &'a [FoundLayer],
    objects: &'a [Object],
    layer_of_mark: HashMap<[u8; 16], usize>,
    object_of_mark: HashMap<[u8; 16], usize>,
}

/// Where each mark is first met in a list.
fn first_of<T>(list: &[T], mark: impl Fn(&T) -> [u8; 16]) -> HashMap<[u8; 16], usize> {
    let mut first = HashMap::new();
    for (k, item) in list.iter().enumerate() {
        first.entry(mark(item)).or_insert(k);
    }
    first
}

impl<'a> Sheet<'a> {
    pub(super) fn new(d: &'a [u8], found: &'a [FoundLayer], objects: &'a [Object]) -> Self {
        let layer_of_mark = first_of(found, |f| f.1);
        let object_of_mark = first_of(objects, |o| o.mark);
        Sheet { d, found, objects, layer_of_mark, object_of_mark }
    }

    /// The number of the first layer with this mark.
    pub(super) fn layer_marked(&self, mark: &[u8; 16]) -> Option<usize> {
        self.layer_of_mark.get(mark).copied()
    }

    /// The layer of what is written at `at`: the one whose mark comes just before, else the last
    /// layer written before it.
    fn layer_for(&self, at: usize) -> usize {
        let window = self.d.get(at.saturating_sub(220)..at).unwrap_or(&[]);
        // The first layer, in the drawing's order, whose mark is anywhere in the window.
        let marked = window.windows(16).filter_map(|w| self.layer_of_mark.get(w)).min().copied();
        // The layers are found in the order they are written.
        marked.or_else(|| self.found.partition_point(|(place, _, _)| *place < at).checked_sub(1)).unwrap_or(0)
    }

    /// The mark of the shape whose outline is at `i`, on the layer numbered `layer`.
    fn outline_mark(&self, layer: usize, i: usize) -> [u8; 16] {
        // A shape's own mark comes just before the mark of its layer.
        let window = self.d.get(i.saturating_sub(220)..i).unwrap_or(&[]);
        let by_layer = self
            .found
            .get(layer)
            .and_then(|(_, m, _)| window.windows(16).rposition(|w| w == m))
            .and_then(|p| p.checked_sub(16))
            .and_then(|p| window.get(p..p + 16))
            .and_then(|m| m.try_into().ok())
            .unwrap_or([0; 16]);
        // The object this outline belongs to says so more surely, whatever its kind.
        let holder = self
            .objects
            .partition_point(|o| o.at < i)
            .checked_sub(1)
            .map(|k| &self.objects[k])
            .filter(|o| i - o.at < 220 && o.children.is_none());
        holder.map_or(by_layer, |o| o.mark)
    }

    /// Every outline drawn on the sheet, with its layer, its mark and its tabs.
    pub(super) fn outlines(&self) -> Drawn {
        let d = self.d;
        let mut drawn = Drawn::default();
        // Toolpath previews keep their own outlines in the same stream. Newer files mark each real
        // shape with a version string just before it; older ones have no previews to confuse it with.
        let marker = b"Vectric__Version";
        let marked = d.windows(marker.len()).any(|w| w == marker);
        let mut i = 0;
        while i + 8 < d.len() {
            let starts = d[i..i + 4] == [2, 0, 0, 0];
            // ...the marker, a number, 36 characters of identifier, then this.
            let good = starts && (!marked || (i >= 44 + marker.len() && &d[i - 44 - marker.len()..i - 44] == marker));
            let outline = if good { contour_body(d, i + 4).and_then(|body| outline_spans_at(d, body)) } else { None };
            let Some((path, end, spans)) = outline else {
                i += 1;
                continue;
            };
            drawn.tabs.push(tabs_after(d, end, &path.pts, &spans, path.closed));
            let layer = self.layer_for(i);
            let mark = self.outline_mark(layer, i);
            drawn.shapes.push((layer, path));
            drawn.marks.push(mark);
            i = end;
        }
        drawn
    }

    /// Text, kept as text blocks: each letter's outlines are placed along the block's base line.
    /// Gives the marks of the blocks taken.
    pub(super) fn texts(&self, drawn: &mut Drawn) -> Vec<[u8; 16]> {
        let objects = self.objects;
        let mut texts = Vec::new();
        for (mark, layer_mark, paths, at) in text_blocks(self.d) {
            // A text with no layer of its own is a dimension's number (or its own words),
            // written inside the dimension, whose head comes 165 to 177 bytes before (all 65 of a
            // big job of the person's): it goes on the dimension's layer, with the dimension's lines.
            // One held by nothing found is left out.
            let holder =
                || objects.partition_point(|o| o.at < at).checked_sub(1).map(|k| &objects[k]).filter(|o| at - o.at < 400).map(|o| o.layer);
            let Some(layer) = self.layer_marked(&layer_mark).or_else(|| holder().and_then(|l| self.layer_marked(&l))) else {
                continue;
            };
            texts.push(mark);
            for path in paths {
                drawn.shapes.push((layer, path));
                drawn.marks.push(mark);
                drawn.tabs.push(Vec::new());
            }
        }
        texts
    }

    /// Some shapes (holes made by some tools) have no version string before them: their mark
    /// comes twice, with six bytes between, then the outline; others have the mark once, six
    /// bytes, then the outline's class tag directly. Taken only when a toolpath or a group names
    /// them (`wanted`), so the toolpath previews kept in the same stream stay out.
    pub(super) fn named_shapes(&self, wanted: BTreeSet<[u8; 16]>, drawn: &mut Drawn, used: &mut UsedLayers) {
        let (d, found) = (self.d, self.found);
        // Where each wanted mark is written, found in one pass along the stream.
        let mut places: HashMap<[u8; 16], Vec<usize>> = HashMap::new();
        let looked_for: HashSet<&[u8]> = wanted.iter().map(|m| m.as_slice()).collect();
        for (p, w) in d.windows(16).enumerate() {
            if looked_for.contains(w) {
                if let Ok(m) = <[u8; 16]>::try_from(w) {
                    places.entry(m).or_default().push(p);
                }
            }
        }
        for mark in wanted {
            let mut from = 0;
            for &p in places.get(&mark).map_or(&[][..], Vec::as_slice) {
                // Each place is taken after the one before has been passed, as a search would.
                if p < from {
                    continue;
                }
                from = p + 16;
                let doubled = (d.get(p + 22..p + 38) == Some(mark.as_slice())).then(|| contour_body(d, p + 38)).flatten();
                let Some(body) = doubled.or_else(|| contour_body(d, p + 22)) else { continue };
                if let Some((path, _)) = outline_at(d, body) {
                    let layer = self
                        .object_of_mark
                        .get(&mark)
                        .and_then(|k| self.objects.get(*k))
                        .and_then(|o| self.layer_marked(&o.layer))
                        .unwrap_or_else(|| self.layer_for(p));
                    if used.map.get(layer).is_none_or(|l| *l == usize::MAX) {
                        if let Some(slot) = used.map.get_mut(layer) {
                            *slot = used.layers.len();
                            used.layers.push(found.get(layer).map_or_else(
                                || LayerInfo { name: burin_base::i18n::tr("Layer 1").into(), color: [0, 0, 0] },
                                |f| f.2.clone(),
                            ));
                        }
                    }
                    drawn.shapes.push((used.map.get(layer).copied().filter(|l| *l != usize::MAX).unwrap_or(0), path));
                    drawn.marks.push(mark);
                    drawn.tabs.push(Vec::new());
                    break;
                }
            }
        }
    }
}
