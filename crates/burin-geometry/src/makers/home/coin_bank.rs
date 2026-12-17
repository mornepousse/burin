//! A coin bank that looks like a safe: a closed box jointed with fingers, a slot for coins in its top and a
//! door on its front. The door is a plate bigger than its opening, with a dial engraved on it, laid on the front.
//! Above it a round spacer, as thick as the door, is glued to the front round a blind hole; a dowel stands in the
//! hole through the spacer, and the latch turns on the dowel lying on the spacer. Turned down, the latch's
//! far end lies over the door's top edge and holds it; turned aside, the door lifts off.

use super::carcass::Carcass;
use super::engraved_text::engraved_at;
use super::plates::{rectangle, with_window};
use crate::geom::{circle, P};
use crate::makers::joints::jointed;
use crate::makers::storage::holes::with_hole;
use crate::makers::storage::slot::slot;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};
use std::f64::consts::TAU;

/// How much of the front the opening takes, across and up.
const OPENING_ACROSS: f64 = 0.45;
const OPENING_UP: f64 = 0.4;
/// Where the middle of the opening is up the front, as a share of its height.
const OPENING_AT: f64 = 0.45;
/// How far the door reaches past the opening all round, in mm.
const DOOR_OVERLAP: f64 = 12.0;
/// How far the pin is above the door's top edge, in mm.
const PIN_ABOVE_DOOR: f64 = 16.0;
/// The latch's length and width, in mm, and how far its hole is from the end near the pin: the rest of its
/// length reaches down over the door's edge.
const LATCH_LENGTH: f64 = 40.0;
const LATCH_WIDTH: f64 = 20.0;
const LATCH_END: f64 = 10.0;
/// The board left round the pin's hole in the spacer, in mm.
const SPACER_RING: f64 = 4.0;
/// How much board is left between the latch's turning circle and the top of the front, in mm.
const LATCH_ROOM: f64 = 6.0;
/// How much wider than the pin its hole and its pocket are, in mm.
const PIN_PLAY: f64 = 0.2;
/// How deep the pin's pocket in the front goes, as a share of the board.
const PIN_DEPTH_SHARE: f64 = 0.5;
/// The numbers round the dial, and their height as a share of the dial's radius.
const DIAL_NUMBERS: usize = 8;
const NUMBER_SHARE: f64 = 0.28;
/// The dial's radius as a share of the door's smaller side.
const DIAL_SHARE: f64 = 0.3;

/// The bank's settings; lengths in mm, the outside of the box.
const SETTINGS: &[Setting] = &[
    Setting::length("width", "Width", 160.0, 140.0, 400.0),
    Setting::length("depth", "Depth", 120.0, 100.0, 400.0),
    Setting::length("height", "Height", 200.0, 190.0, 400.0),
    Setting::length("slot_length", "Length of the coin slot", 40.0, 20.0, 120.0),
    Setting::length("slot_width", "Width of the coin slot", 12.0, 12.0, 24.0),
    Setting::length("pin", "Diameter of the latch's pin", 8.0, 6.0, 12.0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "coin_bank",
    family: Family::Home,
    name: "Coin Bank",
    about: "A coin bank like a safe: a box with a slot in its top and a door on the front held by a latch that turns on a dowel, with a dial engraved on it.",
    settings: SETTINGS,
    joints: Joints::Fingers,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// Where things are on the front: the opening and the pin.
struct Front {
    opening: [f64; 2],
    middle: P,
    door: [f64; 2],
    pin: P,
}

impl Front {
    fn of(width: f64, height: f64) -> Front {
        let opening = [OPENING_ACROSS * width, OPENING_UP * height];
        let middle = [width / 2.0, OPENING_AT * height];
        let door = [opening[0] + 2.0 * DOOR_OVERLAP, opening[1] + 2.0 * DOOR_OVERLAP];
        let pin = [width / 2.0, middle[1] + door[1] / 2.0 + PIN_ABOVE_DOOR];
        Front { opening, middle, door, pin }
    }
}

/// The floor, the top with its slot, the front with its opening, the back, the two sides, the door and the latch.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let t = common.thickness();
    let (width, depth, height) = (values.get("width"), values.get("depth"), values.get("height"));
    let carcass = Carcass::new([width, depth, height], false, common)?;
    let front = Front::of(width, height);
    let room_up = height - t - LATCH_ROOM - (front.pin[1] + LATCH_END);
    let room_across = width - 2.0 * (t + LATCH_ROOM) - front.door[0];
    if room_up < 0.0 || room_across < 0.0 {
        return Err(MakerProblem::NoRoom { what: "The door and the latch don't fit on the front" });
    }
    let pin = values.get("pin");
    let top = jointed("Top Plate", &carcass.floor(), common);
    let coin_slot = slot([width / 2.0, depth / 2.0], [values.get("slot_length"), values.get("slot_width")], common.relief());
    let front_wall = with_window(jointed("Front", &carcass.wall(), common), front.middle, front.opening, common);
    let front_wall = front_wall.with_pocket(circle(front.pin, (pin + PIN_PLAY) / 2.0), t * PIN_DEPTH_SHARE);
    Ok(vec![
        jointed("Floor", &carcass.floor(), common),
        top.with_cut(coin_slot),
        front_wall,
        jointed("Back", &carcass.wall(), common),
        jointed("Side", &carcass.side(), common).copies(2),
        door(&front),
        spacer(pin, common),
        latch(pin, common),
    ])
}

/// The door: a plate with a dial engraved on it, as a ring and the numbers round it.
fn door(front: &Front) -> Piece {
    let plain = Piece::new("Door", rectangle(front.door[0], front.door[1]));
    let middle = [front.door[0] / 2.0, front.door[1] / 2.0];
    let radius = DIAL_SHARE * front.door[0].min(front.door[1]);
    let mut ring = circle(middle, radius);
    ring.push(ring[0]);
    let ringed = plain.with_engraving(ring);
    let height = NUMBER_SHARE * radius;
    (1..=DIAL_NUMBERS).fold(ringed, |piece, number| {
        let angle = TAU * number as f64 / DIAL_NUMBERS as f64;
        let at = radius - 1.6 * height;
        engraved_at(piece, &number.to_string(), height, [middle[0] + at * angle.sin(), middle[1] + at * angle.cos()])
    })
}

/// The spacer: a washer as thick as the door that lifts the latch to the door's level, glued to the front.
fn spacer(pin: f64, common: &Common) -> Piece {
    let hole = pin + PIN_PLAY;
    let radius = hole / 2.0 + SPACER_RING;
    let washer = Piece::new("Spacer", circle([radius, radius], radius));
    with_hole(washer, [radius, radius], hole, common)
}

/// The latch: a bar with the pin's hole near one end; the rest of the bar reaches over the door's edge.
fn latch(pin: f64, common: &Common) -> Piece {
    let bar = Piece::new("Latch", rectangle(LATCH_WIDTH, LATCH_LENGTH));
    with_hole(bar, [LATCH_WIDTH / 2.0, LATCH_END], pin + PIN_PLAY, common)
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, named, size_of};
    use super::*;

    #[test]
    fn it_makes_the_box_the_door_and_the_latch() {
        let pieces = built(&MAKER, &[]).unwrap();
        let names: Vec<_> = pieces.iter().map(Piece::name).collect();
        assert_eq!(names, ["Floor", "Top Plate", "Front", "Back", "Side", "Door", "Spacer", "Latch"]);
        assert_eq!(named(&pieces, "Side").count(), 2);
    }

    #[test]
    fn the_coin_slot_is_cut_in_the_top_as_long_as_asked() {
        let pieces = built(&MAKER, &[("slot_length", 50.0), ("slot_width", 14.0)]).unwrap();
        let top = named(&pieces, "Top Plate");
        assert_eq!(top.cuts().len(), 1);
        let [long, wide] = size_of(&top.cuts()[0]);
        assert!((long - 50.0).abs() < 2.0 && (wide - 14.0).abs() < 2.0, "{long} {wide}");
        assert!(named(&pieces, "Floor").cuts().is_empty());
    }

    #[test]
    fn the_door_covers_its_opening_all_round() {
        let pieces = built(&MAKER, &[]).unwrap();
        let opening = size_of(&named(&pieces, "Front").cuts()[0]);
        let door = size_of(named(&pieces, "Door").outline());
        assert!(door[0] > opening[0] + 2.0 * 8.0 && door[1] > opening[1] + 2.0 * 8.0, "{door:?} {opening:?}");
    }

    #[test]
    fn the_door_has_a_dial_with_eight_numbers_engraved() {
        let pieces = built(&MAKER, &[]).unwrap();
        let engraved = named(&pieces, "Door").engraved();
        // The ring is one closed line, the numbers are strokes inside it.
        assert!(engraved.len() > 8, "{}", engraved.len());
        assert_eq!(engraved[0].first(), engraved[0].last());
    }

    #[test]
    fn the_front_has_a_pocket_for_the_pin_and_the_latch_a_hole() {
        let pieces = built(&MAKER, &[("pin", 8.0)]).unwrap();
        assert_eq!(named(&pieces, "Front").pockets().len(), 1);
        assert_eq!(named(&pieces, "Latch").drills().len() + named(&pieces, "Latch").cuts().len(), 1);
    }

    #[test]
    fn a_front_too_low_for_the_latch_is_refused() {
        let board = Common::new(30.0, 6.0, 0.2);
        let mut values = Values::starting(SETTINGS);
        values.set(&SETTINGS[2], 190.0);
        assert!(matches!(MAKER.pieces(&values, &board), Err(MakerProblem::NoRoom { .. })));
    }

    #[test]
    fn the_latch_reaches_over_the_top_edge_of_the_closed_door() {
        let pieces = built(&MAKER, &[]).unwrap();
        // The pin and the door are on the front: the pin's pocket and the opening's window give their places.
        let front = named(&pieces, "Front");
        let pin_at = super::super::made::bounds(&front.pockets()[0].0);
        let pin_y = (pin_at.0[1] + pin_at.1[1]) / 2.0;
        let window = super::super::made::bounds(&front.cuts()[0]);
        let door_height = size_of(named(&pieces, "Door").outline())[1];
        let door_top = (window.0[1] + window.1[1]) / 2.0 + door_height / 2.0;
        // The latch hangs from the pin: its far end is as far below the pin as the bar is long past the hole.
        let latch = named(&pieces, "Latch");
        let long = size_of(latch.outline())[1];
        let hole = super::super::made::bounds(&latch.cuts()[0]);
        let hole_y = (hole.0[1] + hole.1[1]) / 2.0;
        let reach_below_pin = long - hole_y;
        assert!(
            pin_y - reach_below_pin < door_top - 5.0,
            "the latch's end is at {}, the door's top edge at {door_top}",
            pin_y - reach_below_pin
        );
        assert!(pin_y > door_top, "the pin is above the door");
    }

    #[test]
    fn the_spacer_is_a_washer_round_the_pin_that_clears_the_door() {
        let pieces = built(&MAKER, &[("pin", 12.0)]).unwrap();
        let spacer = named(&pieces, "Spacer");
        let [wide, high] = size_of(spacer.outline());
        assert!((wide - high).abs() < 1e-6);
        // It stays below the gap between the pin and the door's edge.
        assert!(wide / 2.0 < PIN_ABOVE_DOOR - 3.0, "{wide}");
        assert_eq!(spacer.drills().len() + spacer.cuts().len(), 1);
    }
}
