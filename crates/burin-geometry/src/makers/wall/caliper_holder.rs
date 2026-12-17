//! A seat for a caliper on the wall: a small shelf with a slot the caliper's beam goes through, between
//! two cheeks that keep it from swinging. The cheeks and the seat are held by tabs through slots in the back.

use super::back::{level, Back, SIDE};
use super::hanging::{Hanging, HANG_HOLE, HANG_SINK};
use super::rib::Rib;
use super::room::hole_for_tool;
use super::shelf::{blank, slots};
use crate::makers::storage::slot::slot;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// The relief at the corners of the beam's slot: none, the slot is made bigger so that the cutter's round corners leave room.
const NO_RELIEF: f64 = 0.0;
/// The board left each side of the slot, between it and a cheek, in mm.
const BESIDE: f64 = 15.0;
/// The board left between the slot and the front or the back of the seat, in mm.
const EDGE: f64 = 10.0;
/// How much of a cheek stands above the seat at least, in mm.
const ABOVE_SEAT: f64 = 10.0;

/// The holder's settings; lengths in mm. The seat height is from the bottom of the cheeks to the underside of the seat.
const SETTINGS: &[Setting] = &[
    Setting::length("beam_width", "Width of the beam", 20.0, 10.0, 60.0),
    Setting::length("beam_thickness", "Thickness of the beam", 8.0, 4.25, 20.0),
    Setting::length("depth", "Depth of the seat", 50.0, 30.0, 150.0),
    Setting::length("cheek", "Height of the cheeks", 80.0, 68.0, 250.0),
    Setting::length("seat", "Height of the seat", 40.0, 10.0, 200.0),
    HANG_HOLE,
    HANG_SINK,
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "caliper_holder",
    family: Family::Wall,
    name: "Caliper Holder",
    about: "A seat for the wall with a slot for a caliper's beam, between two cheeks that keep it from swinging.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The back, the cheek made twice, and the seat.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let (t, play) = (common.thickness(), common.play());
    let [beam, thickness] = hole_for_tool([values.get("beam_width"), values.get("beam_thickness")], common);
    let (depth, cheek_height, seat) = (values.get("depth"), values.get("cheek"), values.get("seat"));
    if depth < thickness + 2.0 * EDGE {
        return Err(MakerProblem::NoRoom { what: "The seat is too shallow for the beam" });
    }
    if seat + t + ABOVE_SEAT > cheek_height {
        return Err(MakerProblem::NoRoom { what: "The cheeks are too low for the seat" });
    }
    let inside = beam + 2.0 * BESIDE;
    let cheek = Rib::new("Cheek", vec![[0.0, 0.0], [depth, 0.0], [depth, cheek_height], [0.0, cheek_height]]);
    let slot_width = t + play;
    let left = SIDE + slot_width / 2.0;
    let apart = inside + t;
    let seat_width = inside - play;
    let mut cuts = vec![cheek.slot_in_back(left, level(0.0), common), cheek.slot_in_back(left + apart, level(0.0), common)];
    cuts.extend(slots_between(seat_width, left + apart / 2.0, level(seat), common));
    let width = 2.0 * SIDE + slot_width + apart;
    let back = Back::new(width, cheek_height).with_cuts(cuts).piece(&Hanging::of(values), common)?;
    let beam_slot = slot([seat_width / 2.0, depth / 2.0], [beam, thickness], NO_RELIEF);
    let seat_piece = Piece::new("Seat", blank(seat_width, depth, common).outline(common.relief())).with_cut(beam_slot);
    Ok(vec![back, cheek.piece(common).copies(2), seat_piece])
}

/// The slot in the back for the seat's tab, its middle at `centre` across the back, the underside of the seat at `at`.
fn slots_between(seat_width: f64, centre: f64, at: f64, common: &Common) -> Vec<Vec<[f64; 2]>> {
    let across = slots(seat_width, &[at], common);
    let shift = centre - seat_width / 2.0;
    across.into_iter().map(|cut| cut.into_iter().map(|p| [p[0] + shift, p[1]]).collect()).collect()
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, built_with_cutter, named, size_of, tool_seats};
    use super::*;

    #[test]
    fn two_cheeks_and_a_seat_with_a_slot_for_the_beam() {
        let pieces = built(&MAKER, &[]).unwrap();
        assert_eq!(named(&pieces, "Cheek").count(), 2);
        assert_eq!(named(&pieces, "Seat").cuts().len(), 1);
        assert_eq!(named(&pieces, "Back").cuts().len(), 3);
    }

    #[test]
    fn the_seat_fits_between_the_cheeks() {
        let pieces = built(&MAKER, &[("beam_width", 30.0)]).unwrap();
        // The beam's hole, and the board left each side of it, less the play.
        let hole = hole_for_tool([30.0, 8.0], &Common::new(18.0, 6.0, 0.2));
        assert!((named(&pieces, "Seat").size()[0] - (hole[0] + 2.0 * BESIDE - 0.2)).abs() < 1e-6);
    }

    #[test]
    fn cheeks_lower_than_the_seat_are_refused() {
        let refused = built(&MAKER, &[("cheek", 70.0), ("seat", 70.0)]);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }

    #[test]
    fn a_square_beam_of_the_size_asked_seats_in_its_slot_with_a_small_and_a_big_cutter() {
        for cutter in [6.0, 12.0] {
            let changes = [("beam_width", 30.0), ("beam_thickness", 20.0), ("depth", 60.0)];
            let pieces = built_with_cutter(&MAKER, &changes, cutter).unwrap();
            let hole = size_of(&named(&pieces, "Seat").cuts()[0]);
            assert!(tool_seats(hole, [30.0, 20.0], cutter / 2.0), "cutter {cutter}: hole {hole:?}");
        }
    }

    #[test]
    fn the_beam_at_the_start_values_seats_too() {
        let pieces = built(&MAKER, &[]).unwrap();
        let hole = size_of(&named(&pieces, "Seat").cuts()[0]);
        assert!(tool_seats(hole, [20.0, 8.0], 3.0), "{hole:?}");
    }
}
