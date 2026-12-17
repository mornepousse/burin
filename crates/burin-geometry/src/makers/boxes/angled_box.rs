//! A long box whose two ends are cut into several sides, as half of a polygon: the walls stand in slots of the floor
//! like those of the polygonal box, and meet end to end, leaving a wedge open on the outside of every corner.

use super::footprint::{end_side, ends_take, Footprint};
use super::polygon_walls::{PolygonWalls, CLOSED, TOPS};
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// The box's settings; lengths in mm, measured inside the walls.
const SETTINGS: &[Setting] = &[
    Setting::length("width", "Inside length", 240.0, 100.0, 1200.0),
    Setting::length("depth", "Inside width", 120.0, 80.0, 600.0),
    Setting::length("height", "Height of the walls", 90.0, 30.0, 600.0),
    Setting::count("end_sides", "Sides at each end", 3, 2, 8),
    Setting::choice("top", "Top", TOPS, 0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "angled_box",
    family: Family::Boxes,
    name: "Box with Angled Ends",
    about: "A box with straight long sides and each end cut into several sides. Each wall stands in a slot of the floor; the corners are left open on the outside, as boards can't be mitred in a flat cut.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The floor, the top when it is closed, and the long and the end walls.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let (length, depth, per_end) = (values.get("width"), values.get("depth"), values.count("end_sides"));
    let end = end_side(depth, per_end);
    let long = length - ends_take(end, per_end);
    if long < common.cutter() {
        return Err(MakerProblem::NoRoom { what: "The box is too short for the sides of its ends" });
    }
    let footprint = Footprint::elongated(long, end, per_end);
    let closed = values.count("top") == CLOSED;
    PolygonWalls::new(&footprint, values.get("height"), closed, common).pieces(&["Long Wall", "End Wall"])
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, named, size_of};
    use super::*;
    use crate::makers::find;

    #[test]
    fn it_is_in_the_catalogue() {
        assert!(find("angled_box").is_some_and(|m| m.family == Family::Boxes));
    }

    #[test]
    fn two_long_walls_and_a_wall_for_each_side_of_the_ends() {
        let pieces = built(&MAKER, &[("end_sides", 3.0)]).unwrap();
        assert_eq!(pieces.iter().map(Piece::name).collect::<Vec<_>>(), ["Floor", "Long Wall", "End Wall"]);
        assert_eq!(named(&pieces, "Long Wall").count(), 2);
        assert_eq!(named(&pieces, "End Wall").count(), 6);
        assert_eq!(named(&pieces, "Floor").cuts().len(), 8);
    }

    #[test]
    fn the_floor_is_as_deep_as_the_inside_with_a_board_and_a_cutter_of_wood_each_side() {
        // The two long sides are straight along the depth's two limits: the floor is the inside grown by a board and
        // the wood round the slots, which is a cutter and the play.
        let pieces = built(&MAKER, &[("depth", 100.0)]).unwrap();
        let [_, floor_depth] = size_of(named(&pieces, "Floor").outline());
        assert!((floor_depth - (100.0 + 2.0 * (18.0 + 6.0 + 0.2))).abs() < 1e-6, "{floor_depth}");
    }

    #[test]
    fn the_end_sides_are_the_same_length_and_the_long_ones_are_longer_than_them() {
        let pieces = built(&MAKER, &[]).unwrap();
        let long = size_of(named(&pieces, "Long Wall").outline())[0];
        let end = size_of(named(&pieces, "End Wall").outline())[0];
        assert!(long > end, "{long} {end}");
    }

    #[test]
    fn a_box_too_short_for_the_sides_of_its_ends_is_refused() {
        let refused = built(&MAKER, &[("width", 100.0), ("depth", 600.0), ("end_sides", 8.0)]);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }

    #[test]
    fn the_slots_of_two_walls_leave_a_cutter_of_wood_between_them() {
        for per_end in 2..=8 {
            let pieces = built(&MAKER, &[("end_sides", per_end as f64), ("width", 600.0), ("depth", 300.0)]).unwrap();
            super::super::made::keep_apart(named(&pieces, "Floor").cuts(), 6.0);
        }
    }
}
