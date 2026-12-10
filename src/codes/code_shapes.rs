//! A code as shapes to cut.

use crate::geom::Path;

#[derive(Clone, Debug, PartialEq)]
pub struct CodeShapes {
    /// What is to be cut: closed outlines anticlockwise, holes in them clockwise. The bottom left
    /// of the whole code, its quiet zone and border included, is at 0, 0.
    pub paths: Vec<Path>,
    /// The size of the whole code, its quiet zone and border included.
    pub width: f64,
    pub height: f64,
    /// The side of the smallest square, or the width of the thinnest bar: the narrowest place a
    /// tool has to go through.
    pub module: f64,
}

impl CodeShapes {
    /// Whether a flat tool this wide gets everywhere in the code. (A V-bit carves any width.)
    pub fn lets_through(&self, diameter: f64) -> bool {
        diameter < self.module
    }
}
