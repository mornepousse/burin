//! The table of every model.

use super::boxes::open_box;
use super::maker::Maker;
use super::mechanical::hole_pattern;
use super::storage::{
    bottle_stack, can_rack, card_holder, compartment_tray, divider_tray, drill_box, paint_box, pen_holder, slanted_tray, spice_rack,
    stepped_tray, storage_shelf,
};

/// Every model, by family.
pub static MAKERS: &[Maker] = &[
    open_box::MAKER,
    hole_pattern::MAKER,
    compartment_tray::MAKER,
    divider_tray::MAKER,
    slanted_tray::MAKER,
    stepped_tray::MAKER,
    card_holder::MAKER,
    drill_box::MAKER,
    pen_holder::MAKER,
    paint_box::MAKER,
    storage_shelf::MAKER,
    spice_rack::MAKER,
    can_rack::MAKER,
    bottle_stack::MAKER,
];

/// The table of every model, by family.
pub fn catalogue() -> &'static [Maker] {
    MAKERS
}

/// The model with this key.
pub fn find(key: &str) -> Option<&'static Maker> {
    MAKERS.iter().find(|m| m.key == key)
}
