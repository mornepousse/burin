//! A code as shapes to cut.

use crate::geometry::geom::Path;

#[derive(Clone, Debug, PartialEq)]
pub struct CodeShapes {
    /// What is to be cut: closed outlines anticlockwise, holes in them clockwise. The bottom left
    /// of the whole code, its quiet zone and border included, is at 0, 0.
    pub paths: Vec<Path>,
    /// The size of the whole code, its quiet zone and border included.
    pub width: f64,
    pub height: f64,
    /// The side of the smallest square, or the width of the thinnest bar.
    pub module: f64,
    /// The narrowest place a tool has to go through: a square's side, a dot's width, the neck
    /// between two hexagons that touch.
    pub narrowest: f64,
}

impl CodeShapes {
    /// What is around the shapes, as far as the edge of the code, in their place.
    pub(super) fn inverted(mut self) -> CodeShapes {
        self.paths.iter_mut().for_each(|p| p.pts.reverse());
        let (width, height) = (self.width, self.height);
        self.paths.insert(0, Path::closed(vec![[0.0, 0.0], [width, 0.0], [width, height], [0.0, height]]));
        self
    }

    /// Whether a flat tool this wide gets everywhere in the code. (A V-bit carves any width.)
    pub fn lets_through(&self, diameter: f64) -> bool {
        diameter < self.narrowest
    }
}
