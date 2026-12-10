//! The small types of a dimension and its handles.

use super::span::Span;
use crate::geom::P;
use serde::{Deserialize, Serialize};

/// What a dimension's lines don't say by themselves.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Mark {
    /// Follows the line from one end to the other, rather than keeping its own way.
    pub along: bool,
    pub decimals: usize,
    /// The words it says; the length it measures when empty.
    #[serde(default)]
    pub text: String,
    /// How far its text was dragged from its usual place, along the dimension and up from it, for
    /// text of height 1.
    #[serde(default)]
    pub place: [f64; 2],
}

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
