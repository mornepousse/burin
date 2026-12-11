//! The small types of a dimension and its handles.

use crate::geom::P;
use crate::project::dimension::Span;

/// A handle of a dimension.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Grip {
    From,
    To,
    Line,
    Text,
}

/// A handle being dragged: the dimension as it was, and where it was grabbed.
#[derive(Clone, Debug)]
pub(crate) struct Pull {
    pub id: u64,
    pub(super) grip: Grip,
    pub(super) start: P,
    pub(super) span: Span,
    pub(super) place: [f64; 2],
    pub(super) changed: bool,
}
