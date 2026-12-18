//! The small types the painter keeps.

use burin_geometry::geom::{Path, P};

/// The path being drawn: its outlines done, the one in hand, and the pen.
#[derive(Clone, Default)]
pub(super) struct Pen {
    pub(super) path: Vec<Path>,
    pub(super) current: Vec<P>,
    pub(super) start: P,
    pub(super) at: P,
    /// The pen has been put somewhere since the path began.
    pub(super) placed: bool,
    /// Points of the path were refused by the budget: it is left out whole.
    pub(super) cut: bool,
    /// The points the path holds, counted as they are made.
    pub(super) points: usize,
}
