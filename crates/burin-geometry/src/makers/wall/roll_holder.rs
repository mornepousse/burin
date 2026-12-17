//! A holder for a roll of kitchen paper or tape: two arms stand out of a back board, each with a notch
//! in its top for a dowel to rest in, the roll threaded on the dowel between them. The arms are held by
//! tabs through slots in the back.

use super::back::{level, Back, SIDE};
use super::hanging::{Hanging, HANG_HOLE, HANG_SINK};
use super::rib::Rib;
use super::room::cutter_fits;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// How much wider than the dowel the notch is, in mm.
const AXLE_ROOM: f64 = 1.0;
/// How far the roll stays from the wall, in mm.
const WALL_ROOM: f64 = 10.0;
/// How much deeper than the dowel's width the notch goes, in mm.
const NOTCH_EXTRA: f64 = 6.0;
/// The board left under the notch and beyond it, in mm.
const WOOD_LEFT: f64 = 14.0;
/// The board left under the bottom of the notch, in mm.
const UNDER_NOTCH: f64 = 24.0;

/// The holder's settings; lengths in mm. The roll's width is the space between the two arms.
const SETTINGS: &[Setting] = &[
    Setting::length("roll_width", "Width of the roll", 100.0, 30.0, 400.0),
    Setting::length("roll_diameter", "Diameter of the roll", 120.0, 50.0, 300.0),
    Setting::length("axle", "Diameter of the dowel", 14.0, 7.75, 40.0),
    HANG_HOLE,
    HANG_SINK,
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "roll_holder",
    family: Family::Wall,
    name: "Roll Holder",
    about: "Two arms for the wall with a notch for a dowel, to hold a roll of kitchen paper or tape.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The back and the arm, made twice.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let (t, play) = (common.thickness(), common.play());
    let (roll_width, roll_diameter, axle) = (values.get("roll_width"), values.get("roll_diameter"), values.get("axle"));
    let notch = axle + AXLE_ROOM;
    cutter_fits("A notch", notch, common)?;
    let notch_depth = axle + NOTCH_EXTRA;
    let axle_at = roll_diameter / 2.0 + WALL_ROOM;
    let (reach, height) = (axle_at + notch / 2.0 + WOOD_LEFT, notch_depth + UNDER_NOTCH);
    let body = vec![
        [0.0, 0.0],
        [reach, 0.0],
        [reach, height],
        [axle_at + notch / 2.0, height],
        [axle_at + notch / 2.0, height - notch_depth],
        [axle_at - notch / 2.0, height - notch_depth],
        [axle_at - notch / 2.0, height],
        [0.0, height],
    ];
    let arm = Rib::new("Arm", body);
    let slot_width = t + play;
    let left = SIDE + slot_width / 2.0;
    let apart = roll_width + t;
    let cuts = vec![arm.slot_in_back(left, level(0.0), common), arm.slot_in_back(left + apart, level(0.0), common)];
    let width = 2.0 * SIDE + slot_width + apart;
    let back = Back::new(width, height).with_cuts(cuts).piece(&Hanging::of(values), common)?;
    Ok(vec![back, arm.piece(common).copies(2)])
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, middle_of, named};
    use super::*;

    #[test]
    fn two_arms_stand_a_roll_wide_apart() {
        let pieces = built(&MAKER, &[("roll_width", 120.0)]).unwrap();
        assert_eq!(named(&pieces, "Arm").count(), 2);
        let back = named(&pieces, "Back");
        assert!((middle_of(&back.cuts()[1])[0] - middle_of(&back.cuts()[0])[0] - 138.0).abs() < 1e-6);
    }

    #[test]
    fn a_bigger_roll_makes_longer_arms() {
        let small = built(&MAKER, &[("roll_diameter", 80.0)]).unwrap();
        let big = built(&MAKER, &[("roll_diameter", 160.0)]).unwrap();
        assert!((named(&big, "Arm").size()[0] - named(&small, "Arm").size()[0] - 40.0).abs() < 1e-6);
    }

    #[test]
    fn the_notch_is_as_wide_as_the_dowel_and_a_millimetre() {
        let pieces = built(&MAKER, &[("axle", 20.0)]).unwrap();
        let outline = named(&pieces, "Arm").outline();
        let height = outline.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
        let reach = outline.iter().map(|p| p[0]).fold(f64::MIN, f64::max);
        // The top of the arm is level on both sides of the notch: the points of its sides, at the top.
        let sides: Vec<f64> = outline.iter().filter(|p| (p[1] - height).abs() < 1e-9 && p[0] < reach - 1e-9).map(|p| p[0]).collect();
        let widest = sides.windows(2).map(|w| (w[0] - w[1]).abs()).fold(0.0, f64::max);
        assert!(widest > 21.0 - 1e-6, "{sides:?}");
    }
}
