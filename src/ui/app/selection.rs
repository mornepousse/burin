//! `Selection`: what is chosen in the project.

use crate::geom::P;
use std::collections::HashSet;
use std::sync::Arc;

/// What is chosen in the project: shapes, a toolpath, a component of the 3D model, and how a chosen
/// shape is taken hold of (its handles, its points, the centre it turns about).
///
/// Shapes are known by their ids; toolpaths and components by their place in the project's lists, so
/// deleting one can leave a place that no longer exists: read them with `get`.
#[derive(Default)]
pub(in crate::ui) struct Selection {
    /// The shapes chosen, by id, in the order they were chosen.
    pub shapes: Vec<u64>,
    /// The toolpath chosen, by its place in the list.
    pub toolpath: Option<usize>,
    /// The component of the 3D model chosen, by its place in the list.
    pub component: Option<usize>,
    /// The selection whose resizing handles are showing, after a click on what was already selected.
    pub handles_on: Option<Vec<u64>>,
    /// The curve points picked with the node tool: (shape, anchor).
    pub picked_nodes: Vec<(u64, usize)>,
    /// Moving a shape of a piece leaves the rest of the piece where it is.
    pub adjust_piece: bool,
    /// Where each selection turns about, once moved away from its middle: by the shapes chosen
    /// (in order of their ids), so each shape or set of shapes keeps its own.
    pub rotate_centres: std::collections::HashMap<Vec<u64>, P>,
    /// The rotation centre, once moved, stays where it was put: for the next clicks and for
    /// other shapes chosen, until put back in the middle.
    pub keep_rotate_centre: bool,
}

impl Selection {
    /// The shapes chosen, to look shapes up in: quick however many there are.
    pub(in crate::ui) fn chosen(&self) -> Chosen {
        Chosen(Arc::new(self.shapes.iter().copied().collect()))
    }

    /// What the rotation centre is kept under: the shapes chosen, in order of their ids.
    pub(super) fn centre_key(&self) -> Vec<u64> {
        let mut ids = self.shapes.clone();
        ids.sort_unstable();
        ids
    }

    /// Moves the rotation centre (or, with None, puts it back in the middle).
    pub(in crate::ui) fn set_rotation_centre(&mut self, at: Option<P>) {
        let key = self.centre_key();
        match at {
            Some(p) => {
                self.rotate_centres.insert(key, p);
            }
            None => {
                self.rotate_centres.remove(&key);
            }
        }
    }
}

/// The ids of the shapes chosen, to look shapes up in.
#[derive(Clone)]
pub(in crate::ui) struct Chosen(Arc<HashSet<u64>>);

impl Chosen {
    pub(in crate::ui) fn has(&self, id: u64) -> bool {
        self.0.contains(&id)
    }
}
