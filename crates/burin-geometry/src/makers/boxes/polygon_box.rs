//! A box whose floor is a regular polygon: its walls stand on the floor round it, each held by a tab that goes
//! through a slot in the floor, and by a plate on top when the box is closed.
//!
//! Boards can't be mitred in a flat cut, so the walls meet end to end at their inside corners and leave a wedge
//! open on the outside of each corner: the sharper the corner, the wider the wedge (see [`Footprint::corner_gap`]).

use super::footprint::Footprint;
use super::polygon_walls::{PolygonWalls, CLOSED, TOPS};
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// The box's settings; lengths in mm. The radius is from the middle to an inside corner.
const SETTINGS: &[Setting] = &[
    Setting::count("sides", "Sides", 8, 3, 12),
    Setting::length("radius", "Radius to the inside corners", 90.0, 40.0, 600.0),
    Setting::length("height", "Height of the walls", 90.0, 30.0, 600.0),
    Setting::choice("top", "Top", TOPS, 0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "polygon_box",
    family: Family::Boxes,
    name: "Polygonal Box",
    about: "A box with three to twelve equal sides. Each wall stands in a slot of the floor; the corners are left open on the outside, as boards can't be mitred in a flat cut.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The floor, the top when it is closed, and the walls.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let footprint = Footprint::regular(values.count("sides"), values.get("radius"));
    let closed = values.count("top") == CLOSED;
    PolygonWalls::new(&footprint, values.get("height"), closed, common).pieces(&["Wall"])
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, named, size_of};
    use super::*;
    use crate::makers::find;

    #[test]
    fn it_is_in_the_catalogue() {
        assert!(find("polygon_box").is_some_and(|m| m.family == Family::Boxes));
    }

    #[test]
    fn a_box_of_eight_sides_has_eight_equal_walls_and_a_floor() {
        let pieces = built(&MAKER, &[]).unwrap();
        assert_eq!(pieces.iter().map(Piece::name).collect::<Vec<_>>(), ["Floor", "Wall"]);
        assert_eq!(named(&pieces, "Wall").count(), 8);
        assert_eq!(named(&pieces, "Floor").cuts().len(), 8, "one slot for each wall");
    }

    #[test]
    fn the_number_of_sides_is_the_number_of_walls_and_of_slots() {
        for sides in [3.0, 5.0, 12.0] {
            let pieces = built(&MAKER, &[("sides", sides), ("radius", 200.0)]).unwrap();
            assert_eq!(named(&pieces, "Wall").count(), sides as usize);
            assert_eq!(named(&pieces, "Floor").cuts().len(), sides as usize);
        }
    }

    #[test]
    fn a_wall_is_as_long_as_a_side_of_the_polygon_and_as_tall_as_asked_with_its_tab() {
        let pieces = built(&MAKER, &[("sides", 6.0), ("radius", 100.0), ("height", 80.0)]).unwrap();
        let [width, height] = size_of(named(&pieces, "Wall").outline());
        // A hexagon's side is its radius; the tab at the foot is a board.
        assert!((width - 100.0).abs() < 1e-9, "{width}");
        assert!((height - 98.0).abs() < 1e-9, "{height}");
    }

    #[test]
    fn a_closed_box_has_a_second_plate_and_tabs_at_both_ends_of_its_walls() {
        let open = built(&MAKER, &[]).unwrap();
        let closed = built(&MAKER, &[("top", 1.0)]).unwrap();
        assert_eq!(named(&closed, "Floor and Top").count(), 2);
        let [_, open_height] = size_of(named(&open, "Wall").outline());
        let [_, closed_height] = size_of(named(&closed, "Wall").outline());
        assert!((closed_height - open_height - 18.0).abs() < 1e-9);
    }

    #[test]
    fn the_slots_of_two_walls_leave_a_cutter_of_wood_between_them_at_every_count_of_sides() {
        for sides in 3..=12 {
            let pieces = built(&MAKER, &[("sides", sides as f64), ("radius", 200.0)]).unwrap();
            let floor = named(&pieces, "Floor");
            super::super::made::keep_apart(floor.cuts(), 6.0);
        }
    }
}
