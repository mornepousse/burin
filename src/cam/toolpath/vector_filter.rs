//! Which shapes a toolpath picks by itself.

use super::*;

/// Choosing shapes by what they are, rather than by clicking them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VectorFilter {
    pub open: bool,
    pub closed: bool,
    pub only_circles: bool,
    /// 0 every circle, 1 those matching the tool, 2 those matching `diameter`.
    pub circle_match: u8,
    pub diameter: f64,
    pub tolerance: f64,
    pub visible_layers: bool,
    pub layers: Vec<usize>,
    /// Applied again each time the toolpath is calculated.
    pub associate: bool,
}

impl Default for VectorFilter {
    fn default() -> Self {
        VectorFilter {
            open: false,
            closed: false,
            only_circles: false,
            circle_match: 0,
            diameter: 0.0,
            tolerance: 0.004,
            visible_layers: true,
            layers: Vec::new(),
            associate: false,
        }
    }
}
