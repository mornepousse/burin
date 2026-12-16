//! The table of every model.

use super::boxes::open_box;
use super::maker::Maker;
use super::mechanical::hole_pattern;

/// Every model, by family.
pub static MAKERS: &[Maker] = &[open_box::MAKER, hole_pattern::MAKER];

/// The table of every model, by family.
pub fn catalogue() -> &'static [Maker] {
    MAKERS
}

/// The model with this key.
pub fn find(key: &str) -> Option<&'static Maker> {
    MAKERS.iter().find(|m| m.key == key)
}
