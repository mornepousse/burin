//! A box for a set of dice: a plate with a hexagonal hole for each die, one in the middle and six round it, set
//! in a box jointed with fingers, under a lid that lifts off. The lid has a rim glued under it that goes inside
//! the walls. The first version has no hinge: the lid is a loose plate.

use super::lid_box::LidBox;
use crate::geom::{polygon, P};
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};
use std::f64::consts::FRAC_PI_3;

/// How much board is left between the holes and the edge of the plate, in mm.
const PLATE_EDGE: f64 = 8.0;
/// How much board is left between two holes, in mm.
const WEB: f64 = 6.0;
/// How much wider across the flats a hole is than the die it holds. The foot of a die is a square, which turned the
/// best way fits a hexagon 1.37 times its side wide and turned the worst way needs its diagonal, 1.41 times: with
/// 1.42 a die goes in whichever way it is turned.
const DIE_ROOM: f64 = 1.42;
/// The sine of 60 degrees and the square root of three, for the hexagons' size.
const SIN_60: f64 = 0.866_025_403_784_438_6;
const SQRT_3: f64 = 1.732_050_807_568_877_2;

/// The box's settings; lengths in mm, the outside of the box. The holes are as big as the plate lets them be, and
/// the die is the biggest one the set has: the holes are refused when they can't hold it.
const SETTINGS: &[Setting] = &[
    Setting::length("width", "Width", 150.0, 140.0, 400.0),
    Setting::length("depth", "Depth", 150.0, 140.0, 400.0),
    Setting::length("height", "Height of the walls", 80.0, 70.0, 250.0),
    Setting::length("die", "Side of the biggest die", 16.0, 10.0, 30.0),
    Setting::count("layers", "Boards of the plate", 1, 1, 4),
    Setting::length("grip", "Hole to lift the lid by (0 for none)", 24.0, 0.0, 60.0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "dice_box",
    family: Family::Games,
    name: "Dice Box",
    about: "A box for seven dice, each in its own hexagonal hole, with a lid that lifts off and a rim that keeps it in place.",
    settings: SETTINGS,
    joints: Joints::Fingers,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The box, the plate or plates with the holes, the lid and its rim.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let t = common.thickness();
    let (width, depth, height) = (values.get("width"), values.get("depth"), values.get("height"));
    let layers = values.count("layers");
    if (layers as f64 + 2.0) * t > height {
        return Err(MakerProblem::NoRoom { what: "The box is too low for its plate and the rim of the lid" });
    }
    // A die stands on the floor: the inside of the box, less the rim of the lid that goes down into it, must hold it.
    let under_the_rim = height - 2.0 * t;
    if under_the_rim < values.get("die") {
        return Err(MakerProblem::NoRoom { what: "A die is taller than the room under the rim of the lid" });
    }
    let lid_box = LidBox::new([width, depth, height], common)?;
    let rim = lid_box.rim();
    let plate = dice_plate(&lid_box, values.get("die"), layers)?;
    let mut pieces = lid_box.walls();
    pieces.extend([plate, lid_box.lid(values.get("grip")), rim]);
    Ok(pieces)
}

/// The plate that stands on the floor: as big as the room inside less the rim's, with the seven holes. The holes
/// are as wide as the plate allows; refused when they are too small for the die.
fn dice_plate(lid_box: &LidBox, die: f64, layers: usize) -> Result<Piece, MakerProblem> {
    let room = lid_box.rim_room();
    let [inside_width, inside_depth] = lid_box.inside();
    let size = [inside_width - 2.0 * room, inside_depth - 2.0 * room];
    let across_flats = hole_width(size);
    if across_flats < DIE_ROOM * die {
        return Err(MakerProblem::NoRoom { what: "The die doesn't fit in the holes of the plate" });
    }
    let middle = [size[0] / 2.0, size[1] / 2.0];
    let mut plate = Piece::new("Dice Plate", vec![[0.0, 0.0], [size[0], 0.0], size, [0.0, size[1]]]);
    for centre in hole_centres(middle, across_flats) {
        plate = plate.with_cut(hexagon(centre, across_flats));
    }
    Ok(plate.copies(layers))
}

/// How wide across the flats the holes are, when the seven of them fill a plate of this size with the edge and the
/// webs left: the number the width allows, or the depth when that is smaller.
fn hole_width(plate: [f64; 2]) -> f64 {
    let along_width = (plate[0] - 2.0 * PLATE_EDGE - 2.0 * WEB) / 3.0;
    let along_depth = (plate[1] - 2.0 * PLATE_EDGE - SQRT_3 * WEB) / (2.0 * (SIN_60 + 1.0 / SQRT_3));
    along_width.min(along_depth)
}

/// The middle of the seven holes: one at `middle` and six round it, a hole's width and a web apart.
fn hole_centres(middle: P, across_flats: f64) -> Vec<P> {
    let step = across_flats + WEB;
    let mut centres = vec![middle];
    for k in 0..6 {
        let angle = FRAC_PI_3 * k as f64;
        centres.push([middle[0] + step * angle.cos(), middle[1] + step * angle.sin()]);
    }
    centres
}

/// A hexagon with its flats facing the holes round it, `across_flats` wide, going clockwise like a hole does.
fn hexagon(centre: P, across_flats: f64) -> Vec<P> {
    let corner_radius = across_flats / SQRT_3;
    let mut corners = polygon(centre, corner_radius, 6);
    corners.reverse();
    corners
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, middle_of, named, size_of};
    use super::*;

    #[test]
    fn it_makes_the_box_the_plate_the_lid_and_its_rim() {
        let pieces = built(&MAKER, &[]).unwrap();
        let names: Vec<_> = pieces.iter().map(Piece::name).collect();
        assert_eq!(names, ["Floor", "Wall", "Side", "Dice Plate", "Lid", "Lid Rim"]);
    }

    #[test]
    fn the_plate_has_seven_hexagonal_holes_six_round_the_one_in_the_middle() {
        let pieces = built(&MAKER, &[]).unwrap();
        let plate = named(&pieces, "Dice Plate");
        assert_eq!(plate.cuts().len(), 7);
        assert!(plate.cuts().iter().all(|hole| hole.len() == 6));
        let plate_middle = middle_of(plate.outline());
        let middles: Vec<P> = plate.cuts().iter().map(|hole| middle_of(hole)).collect();
        let at_the_middle = middles.iter().filter(|m| (m[0] - plate_middle[0]).abs() < 1e-6 && (m[1] - plate_middle[1]).abs() < 1e-6);
        assert_eq!(at_the_middle.count(), 1);
    }

    #[test]
    fn every_hole_holds_the_die_and_the_webs_between_them_are_as_wide_as_asked() {
        let pieces = built(&MAKER, &[("die", 16.0)]).unwrap();
        let holes = named(&pieces, "Dice Plate").cuts();
        let across_flats = size_of(&holes[0])[0];
        assert!(across_flats >= DIE_ROOM * 16.0 - 1e-6, "{across_flats}");
        let (middle, next) = (middle_of(&holes[0]), middle_of(&holes[1]));
        let apart = (middle[0] - next[0]).hypot(middle[1] - next[1]);
        assert!((apart - (across_flats + WEB)).abs() < 1e-6, "{apart}");
    }

    #[test]
    fn the_plate_goes_inside_the_walls_and_stacks_as_many_boards_as_asked() {
        let pieces = built(&MAKER, &[("layers", 2.0), ("height", 100.0)]).unwrap();
        let plate = named(&pieces, "Dice Plate");
        assert_eq!(plate.count(), 2);
        let [wide, deep] = size_of(plate.outline());
        assert!(wide < 150.0 - 36.0 && deep < 150.0 - 36.0, "{wide} {deep}");
    }

    #[test]
    fn the_lid_has_its_grip_hole_unless_it_is_left_out() {
        let with = built(&MAKER, &[]).unwrap();
        assert_eq!(named(&with, "Lid").cuts().len() + named(&with, "Lid").drills().len(), 1);
        let without = built(&MAKER, &[("grip", 0.0)]).unwrap();
        assert!(named(&without, "Lid").cuts().is_empty() && named(&without, "Lid").drills().is_empty());
    }

    #[test]
    fn a_die_too_big_for_the_holes_and_a_box_too_low_for_its_layers_are_refused() {
        assert!(matches!(built(&MAKER, &[("die", 30.0)]), Err(MakerProblem::NoRoom { .. })));
        assert!(matches!(built(&MAKER, &[("layers", 4.0)]), Err(MakerProblem::NoRoom { .. })));
    }

    #[test]
    fn a_die_taller_than_the_room_under_the_rim_of_the_lid_is_refused() {
        // On a 21 mm board the room under the rim is 70 - 42 = 28: a die of 28 is held, one of 29 is not.
        let thick = Common::new(21.0, 4.0, 0.2);
        let mut values = Values::starting(SETTINGS);
        for (key, v) in [("width", 400.0), ("depth", 400.0), ("height", 70.0), ("die", 28.0)] {
            let setting = SETTINGS.iter().find(|s| s.key() == key).unwrap();
            values.set(setting, v);
        }
        let allowed = MAKER.pieces(&values, &thick);
        assert!(allowed.is_ok(), "{allowed:?}");
        let die = SETTINGS.iter().find(|s| s.key() == "die").unwrap();
        values.set(die, 29.0);
        let refused = MAKER.pieces(&values, &thick);
        assert!(
            matches!(refused, Err(MakerProblem::NoRoom { what: "A die is taller than the room under the rim of the lid" })),
            "{refused:?}"
        );
    }

    #[test]
    fn a_die_the_plate_accepts_turns_any_way_in_its_hole() {
        // The diagonal of the die's foot is the most a hexagon's width, across its flats, must hold.
        let mut accepted = 0;
        for die in 10..=30 {
            let Ok(pieces) = built(&MAKER, &[("die", die as f64)]) else { continue };
            let across_flats = size_of(&named(&pieces, "Dice Plate").cuts()[0])[0];
            assert!(across_flats >= die as f64 * std::f64::consts::SQRT_2, "die {die}: hole {across_flats}");
            accepted += 1;
        }
        assert!(accepted >= 5, "{accepted} sizes of die are accepted");
    }

    #[test]
    fn the_sizes_of_the_hexagon_follow_from_its_width() {
        let corners = hexagon([0.0, 0.0], 24.0);
        let wide = size_of(&corners);
        assert!((wide[0] - 24.0).abs() < 1e-9, "{wide:?}");
        assert!((wide[1] - 24.0 * 2.0 / SQRT_3).abs() < 1e-9);
    }
}
