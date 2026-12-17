//! The layers a maker puts its shapes on, one for each kind of shape: the outlines, the holes of each diameter, the
//! pockets of each depth, the engraving, the mitre lines and the names, each called by what made them, so that the
//! person picks a layer to make a toolpath from and two models placed don't mix.

use super::types::ShapeKind;
use crate::{Doc, Prim};
use burin_base::tf;
use burin_geometry::geom::Path;

/// Puts shapes on the layer of their kind, the layers called after `name`.
pub(crate) struct KindLayers {
    /// What made the shapes, in the current language: a model's name, or "Box".
    name: String,
    /// The layer worked on before, given back at the end.
    before: usize,
}

impl KindLayers {
    /// Shapes made by `name`, the layer worked on kept to be given back.
    pub(crate) fn new(doc: &Doc, name: &str) -> KindLayers {
        KindLayers { name: name.to_string(), before: doc.active_layer }
    }

    /// Adds a shape of this kind on its layer, made the first time; its id.
    pub(crate) fn add(&self, doc: &mut Doc, kind: ShapeKind, paths: Vec<Path>, prim: Prim) -> u64 {
        let layer = self.layer_name(doc, kind);
        doc.active_layer = doc.layer_called(&[layer.as_str()]);
        doc.add_vector(paths, prim)
    }

    /// Gives back the layer worked on before.
    pub(crate) fn done(self, doc: &mut Doc) {
        doc.active_layer = self.before;
    }

    /// The name of the layer for a kind of shape: the maker's name first, sizes in the job's unit.
    fn layer_name(&self, doc: &Doc, kind: ShapeKind) -> String {
        let name = &self.name;
        let size = |v: f64| doc.job.shown(v);
        let unit = doc.job.unit();
        match kind {
            ShapeKind::Outline => tf!("{}: Outlines", name),
            ShapeKind::Hole(dia) => tf!("{}: Holes {} {}", name, size(dia), unit),
            ShapeKind::Pocket(depth) => tf!("{}: Pockets {} {}", name, size(depth), unit),
            ShapeKind::Engraving => tf!("{}: Engraving", name),
            ShapeKind::Mitre => tf!("{}: Mitre lines", name),
            ShapeKind::Label => tf!("{}: Names", name),
        }
    }
}
