//! The ways of ordering the shapes of a toolpath that can be ticked together.

use super::*;

/// The ways of ordering shapes to try. With several, the one with the shortest travel wins.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct OrderChoices {
    pub selection: bool,
    pub left_to_right: bool,
    pub bottom_to_top: bool,
    pub grid: bool,
    pub shortest: bool,
}

impl Default for OrderChoices {
    fn default() -> Self {
        OrderChoices { selection: false, left_to_right: true, bottom_to_top: true, grid: true, shortest: false }
    }
}
