//! `Mark`: what a dimension's lines don't say by themselves.

use serde::{Deserialize, Serialize};

/// What a dimension's lines don't say by themselves.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Mark {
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
