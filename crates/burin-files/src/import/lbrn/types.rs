//! The points and pieces a path of a laser project is made of.

use burin_geometry::geom::P;

/// A point of a path, and the handles of the curves that leave it and come to it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Vertex {
    pub(super) at: P,
    /// The handle of a curve that leaves this point.
    pub(super) out: Option<P>,
    /// The handle of a curve that comes to this point.
    pub(super) back: Option<P>,
}

/// A piece of a path, from one point to another by their numbers in the list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Piece {
    Line(usize, usize),
    Curve(usize, usize),
}

impl Piece {
    pub(super) fn ends(self) -> (usize, usize) {
        match self {
            Piece::Line(a, b) | Piece::Curve(a, b) => (a, b),
        }
    }
}
