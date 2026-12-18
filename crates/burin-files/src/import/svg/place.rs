//! Where an element of the drawing is drawn, and what it is drawn within.

use super::matrix::Matrix;
use super::shape::Units;

/// Where an element is drawn.
#[derive(Clone, Copy)]
pub(super) struct Place {
    pub(super) m: Matrix,
    /// The frame it is in: its size, for percentages.
    pub(super) units: Units,
    pub(super) masked: bool,
    pub(super) visible: bool,
    pub(super) depth: usize,
    pub(super) copies: usize,
}

impl Place {
    pub(super) fn new(m: Matrix, units: Units) -> Place {
        Place { m, units, masked: false, visible: true, depth: 0, copies: 0 }
    }
}
