//! What a solid is made of: flat faces, walls, the shapes and removals it is built from.

use crate::geom::P;

/// A flat face: its height, its loops (outline then holes, seen from above) and which way it faces.
pub(super) struct Flat {
    pub(super) z: f64,
    pub(super) loops: Vec<Vec<P>>,
    pub(super) up: bool,
}

/// A wall all round one slab: its outline, turning with the part on its left, from `low` up to `top`.
#[derive(Clone)]
pub(super) struct Ring {
    pub(super) pts: Vec<P>,
    pub(super) low: f64,
    pub(super) top: f64,
}

/// A carved piece made of flat faces and straight walls, in millimetres.
pub struct Solid {
    pub(super) flats: Vec<Flat>,
    /// The walls by outline, for the STEP file's arcs and cylinders.
    pub(super) rings: Vec<Ring>,
    /// Each wall a flat polygon, its corners anticlockwise seen from outside.
    pub(super) walls: Vec<Vec<[f64; 3]>>,
}

/// Shapes: each an outline turning anticlockwise, then its holes turning clockwise.
pub type Shapes = Vec<Vec<Vec<P>>>;

/// Material taken away down to `depth` from the top.
pub struct Removal {
    pub region: Vec<Vec<P>>,
    pub depth: f64,
}

/// A flat face before it is cut into loops: its height, its shapes, and whether it faces up.
pub(super) type Face = (f64, Shapes, bool);
