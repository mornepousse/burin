//! A box in two parts: a base and a lid that slides down over it. Both are boxes jointed with fingers, the lid one
//! board wider all round than the base, so that its inside goes over the outside of the base with room to spare.

use super::room::room_round;
use crate::makers::home::carcass::Carcass;
use crate::makers::joints::jointed;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// The settings; lengths in mm. The width and the depth are those of the lid, the outside of the whole box; the base
/// is as much smaller as the lid's walls and the room need.
const SETTINGS: &[Setting] = &[
    Setting::length("width", "Width", 200.0, 120.0, 1000.0),
    Setting::length("depth", "Depth", 150.0, 120.0, 1000.0),
    Setting::length("base_height", "Height of the base", 80.0, 80.0, 600.0),
    Setting::length("lid_height", "Height of the lid", 80.0, 80.0, 600.0),
    Setting::length("room", "Room between the lid and the base", 0.4, 0.1, 3.0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "two_part_box",
    family: Family::Boxes,
    name: "Two-Part Box",
    about: "A box made of a base and a lid that slides down over it, both jointed with fingers.",
    settings: SETTINGS,
    joints: Joints::Fingers,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The base and the lid, the lid's inside as big as the base's outside and the room all round.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let t = common.thickness();
    let room = room_round(values.get("room"), common);
    let (width, depth) = (values.get("width"), values.get("depth"));
    let base_size = [width - 2.0 * t - 2.0 * room, depth - 2.0 * t - 2.0 * room, values.get("base_height")];
    let base = Carcass::new(base_size, true, common)?;
    let lid = Carcass::new([width, depth, values.get("lid_height")], true, common)?;
    Ok(vec![
        jointed("Base Floor", &base.floor(), common),
        jointed("Base Wall", &base.wall(), common).copies(2),
        jointed("Base Side", &base.side(), common).copies(2),
        jointed("Lid Top", &lid.floor(), common),
        jointed("Lid Wall", &lid.wall(), common).copies(2),
        jointed("Lid Side", &lid.side(), common).copies(2),
    ])
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, named, size_of};
    use super::*;
    use crate::makers::find;

    #[test]
    fn it_is_in_the_catalogue() {
        assert!(find("two_part_box").is_some_and(|m| m.family == Family::Boxes));
    }

    #[test]
    fn it_has_five_boards_of_base_and_five_of_lid() {
        let pieces = built(&MAKER, &[]).unwrap();
        let count = |prefix: &str| pieces.iter().filter(|p| p.name().starts_with(prefix)).map(Piece::count).sum::<usize>();
        assert_eq!((count("Base"), count("Lid")), (5, 5));
    }

    #[test]
    fn the_lid_is_the_size_asked_all_over() {
        let pieces = built(&MAKER, &[]).unwrap();
        assert_eq!(size_of(named(&pieces, "Lid Top").outline()), [200.0, 150.0]);
        assert_eq!(size_of(named(&pieces, "Lid Wall").outline())[1], 80.0);
    }

    /// The room between the lid's inside and the base's outside on each side, along the width and the depth.
    fn rooms(pieces: &[Piece]) -> [f64; 2] {
        let (lid, base) = (size_of(named(pieces, "Lid Top").outline()), size_of(named(pieces, "Base Floor").outline()));
        [(lid[0] - 2.0 * 18.0 - base[0]) / 2.0, (lid[1] - 2.0 * 18.0 - base[1]) / 2.0]
    }

    #[test]
    fn the_inside_of_the_lid_goes_over_the_outside_of_the_base_with_the_room_asked() {
        for room in rooms(&built(&MAKER, &[]).unwrap()) {
            assert!((room - 0.4).abs() < 1e-9, "{room}");
        }
    }

    #[test]
    fn the_room_is_never_less_than_the_play() {
        for room in rooms(&built(&MAKER, &[("room", 0.1)]).unwrap()) {
            assert!((room - 0.2).abs() < 1e-9, "{room}");
        }
    }

    #[test]
    fn the_lid_goes_over_the_base_for_any_size_that_builds() {
        for (width, depth) in [(120.0, 120.0), (300.0, 200.0), (1000.0, 1000.0)] {
            let pieces = built(&MAKER, &[("width", width), ("depth", depth)]).unwrap();
            for room in rooms(&pieces) {
                assert!(room >= 0.2 - 1e-9, "{room}");
            }
        }
    }

    #[test]
    fn a_base_too_small_for_its_board_is_refused() {
        let refused = MAKER.pieces(&Values::starting(SETTINGS), &Common::new(40.0, 6.0, 0.2));
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }
}
