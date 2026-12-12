//! The model cut into slices, each a component of its own, with the outlines to cut them out.

use crate::{Doc, Vector};
use burin_model3d::gridtools::{outline_of, slice_of, surface_from};
use burin_model3d::relief::{Combine, Component, Grid, Profile};

impl Doc {
    /// Cuts `model` into the slices between these heights, from the bottom up: each a hidden
    /// component "Slice n", and with `boundaries` the outlines where the model reaches its
    /// bottom and top, on a layer of its name.
    pub fn add_slices(&mut self, model: &Grid, bands: &[(f64, f64)], boundaries: bool) {
        let last = bands.len().saturating_sub(1);
        for (i, &(bottom, top)) in bands.iter().enumerate() {
            let name = tf!("Slice {}", i + 1);
            let slice = slice_of(model, bottom, top);
            add_slice_component(self, &name, &slice);
            if boundaries {
                add_slice_boundaries(self, &name, model, bottom, (i < last).then_some(top));
            }
        }
    }
}

/// Makes a slice's heights a component of its name, when there is anything in it.
fn add_slice_component(doc: &mut Doc, name: &str, slice: &Grid) {
    if let Some((surface, height)) = surface_from(slice) {
        // The slices start hidden, so the model looks as it did.
        doc.components.push(Component {
            name: name.to_string(),
            paths: outline_of(slice),
            profile: Profile::Flat,
            height,
            base: 0.0,
            combine: Combine::Add,
            visible: false,
            surface: Some(surface),
            whole: false,
            ..Default::default()
        });
    }
}

/// Draws where the model reaches a slice's bottom, and its top when one is given, on a layer
/// of the slice's name.
fn add_slice_boundaries(doc: &mut Doc, name: &str, model: &Grid, bottom: f64, top: Option<f64>) {
    let above =
        |z: f64| Grid { data: model.data.iter().map(|h| if *h > 0.0 && *h as f64 >= z { 1.0 } else { 0.0 }).collect(), ..model.clone() };
    let mut paths = outline_of(&above(bottom));
    if let Some(top) = top {
        paths.extend(outline_of(&above(top)));
    }
    if paths.is_empty() {
        return;
    }
    let layer = match doc.layers.iter().position(|l| l.name == name) {
        Some(k) => k,
        None => {
            doc.layers.push(crate::Layer::named(name));
            doc.layers.len() - 1
        }
    };
    let id = doc.new_id();
    doc.vectors.push(Vector::new(id, paths, crate::Prim::Free).placed(layer, doc.active_face, doc.active_sheet));
}
