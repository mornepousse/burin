//! The table of every model.

use super::boxes::{
    angled_box, drawer, electronics_box, half_box, notes_holder, open_box, polygon_box, sliding_lid_box, stackable_crate, two_part_box,
    uneven_box,
};
use super::games::{block_puzzle, dice_box, dice_tower, jigsaw, royal_game};
use super::home::{
    bird_house, book_stand, clock, coin_bank, desk_sign, drill_gauge, drill_stand, engraving_frame, fat_ball_feeder, laptop_stand,
    leaflet_display, phone_stand, photo_frame, ramp, shadow_box, spool,
};
use super::maker::Maker;
use super::mechanical::{concave_knob, front_panel, gear, hole_pattern, joined_panel, l_beam, motor_mount, pulley, wavy_knob, z_beam};
use super::storage::{
    bottle_stack, can_rack, card_holder, compartment_tray, divider_tray, drill_box, paint_box, pen_holder, slanted_tray, spice_rack,
    stepped_tray, storage_shelf,
};
use super::wall::{
    caliper_holder, chisel_holder, key_holder, pegboard, pliers_holder, roll_holder, slotted_holder, wall_bin, wall_hook, wall_rack,
    wall_stairs, wrench_holder,
};

/// Every model, by family.
pub static MAKERS: &[Maker] = &[
    open_box::MAKER,
    angled_box::MAKER,
    polygon_box::MAKER,
    sliding_lid_box::MAKER,
    drawer::MAKER,
    stackable_crate::MAKER,
    two_part_box::MAKER,
    half_box::MAKER,
    uneven_box::MAKER,
    electronics_box::MAKER,
    notes_holder::MAKER,
    hole_pattern::MAKER,
    gear::MAKER,
    pulley::MAKER,
    concave_knob::MAKER,
    wavy_knob::MAKER,
    l_beam::MAKER,
    z_beam::MAKER,
    motor_mount::MAKER,
    front_panel::MAKER,
    joined_panel::MAKER,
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
    key_holder::MAKER,
    wall_hook::MAKER,
    chisel_holder::MAKER,
    pliers_holder::MAKER,
    wrench_holder::MAKER,
    roll_holder::MAKER,
    wall_rack::MAKER,
    slotted_holder::MAKER,
    wall_stairs::MAKER,
    pegboard::MAKER,
    wall_bin::MAKER,
    caliper_holder::MAKER,
    bird_house::MAKER,
    fat_ball_feeder::MAKER,
    desk_sign::MAKER,
    photo_frame::MAKER,
    engraving_frame::MAKER,
    book_stand::MAKER,
    laptop_stand::MAKER,
    phone_stand::MAKER,
    leaflet_display::MAKER,
    shadow_box::MAKER,
    clock::MAKER,
    coin_bank::MAKER,
    ramp::MAKER,
    drill_gauge::MAKER,
    drill_stand::MAKER,
    spool::MAKER,
    dice_tower::MAKER,
    dice_box::MAKER,
    block_puzzle::MAKER,
    royal_game::MAKER,
    jigsaw::MAKER,
];

/// The table of every model, by family.
pub fn catalogue() -> &'static [Maker] {
    MAKERS
}

/// The model with this key.
pub fn find(key: &str) -> Option<&'static Maker> {
    MAKERS.iter().find(|m| m.key == key)
}
