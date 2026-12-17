//! A frame for an engraved plate: the front has a window to see it by and, behind the window, a recess the
//! plate sits in; the back closes the recess. The frame either leans back on a stand or hangs by a hole.

use super::plates::{rectangle, with_window};
use super::prop::Prop;
use crate::makers::storage::holes::with_hole;
use crate::makers::storage::slot::slot;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// How much of the plate's edge the front covers, all round, in mm.
const LEDGE: f64 = 6.0;
/// How much deeper the recess is than the plate is thick, in mm.
const DEPTH_ROOM: f64 = 0.5;
/// How much board is left under the recess, in mm.
const FLOOR_LEFT: f64 = 3.0;
/// How far the hanging hole is from the top of the back, in mm.
const HANG_FROM_TOP: f64 = 12.0;
/// The hanging hole's diameter, in mm.
const HANG_HOLE: f64 = 6.0;
/// How much of the frame's height the stand's slope takes.
const STAND_SHARE: f64 = 0.6;
/// The place of the choice "Standing".
const STANDING: usize = 0;

/// The frame's settings; lengths in mm. The visible part is the window, the plate is bigger.
const SETTINGS: &[Setting] = &[
    Setting::length("width", "Visible width", 100.0, 40.0, 400.0),
    Setting::length("height", "Visible height", 100.0, 40.0, 400.0),
    Setting::length("plate", "Thickness of the engraved plate", 5.0, 1.0, 12.0),
    Setting::length("room", "Room round the plate", 1.0, 0.5, 5.0),
    Setting::length("frame", "Width of the frame", 15.0, 10.0, 60.0),
    Setting::choice("mount", "How it is shown", &["Standing", "Hanging"], 0),
    Setting::angle("lean", "Angle from the table", 75.0, 45.0, 80.0).only_when("mount", STANDING),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "engraving_frame",
    family: Family::Home,
    name: "Engraving Frame",
    about: "A frame that holds a thin engraved plate in a recess behind its window; it leans on a stand or hangs.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The front, the back and, standing, the stand.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let depth = values.get("plate") + DEPTH_ROOM;
    if depth > common.thickness() - FLOOR_LEFT {
        return Err(MakerProblem::NoRoom { what: "The engraved plate is too thick for the board" });
    }
    let visible = [values.get("width"), values.get("height")];
    let seat = [visible[0] + 2.0 * (LEDGE + values.get("room")), visible[1] + 2.0 * (LEDGE + values.get("room"))];
    let outer = [seat[0] + 2.0 * values.get("frame"), seat[1] + 2.0 * values.get("frame")];
    let middle = [outer[0] / 2.0, outer[1] / 2.0];
    let front = with_window(Piece::new("Front", rectangle(outer[0], outer[1])), middle, visible, common);
    let front = front.with_pocket(slot(middle, seat, common.relief()), depth);
    let back = Piece::new("Back", rectangle(outer[0], outer[1]));
    if values.count("mount") != STANDING {
        let hung = with_hole(back, [outer[0] / 2.0, outer[1] - HANG_FROM_TOP], HANG_HOLE, common);
        return Ok(vec![front, hung]);
    }
    let stand = Prop::new(outer[1] * STAND_SHARE, values.get("lean"));
    let back = back.with_cut(stand.slot_in_board(outer[0] / 2.0, common));
    Ok(vec![front, back, stand.piece("Stand", common)?])
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, named, size_of};
    use super::*;

    #[test]
    fn standing_it_has_a_front_a_back_and_a_stand() {
        let pieces = built(&MAKER, &[]).unwrap();
        let names: Vec<_> = pieces.iter().map(Piece::name).collect();
        assert_eq!(names, ["Front", "Back", "Stand"]);
    }

    #[test]
    fn hanging_it_has_a_hole_in_the_back_and_no_stand() {
        let pieces = built(&MAKER, &[("mount", 1.0)]).unwrap();
        let names: Vec<_> = pieces.iter().map(Piece::name).collect();
        assert_eq!(names, ["Front", "Back"]);
        assert_eq!(named(&pieces, "Back").drills().len(), 1);
    }

    #[test]
    fn the_recess_is_a_little_deeper_than_the_plate_and_bigger_than_the_window() {
        let pieces = built(&MAKER, &[("plate", 6.0), ("room", 1.0)]).unwrap();
        let front = named(&pieces, "Front");
        assert_eq!(front.pockets().len(), 1);
        assert!((front.pockets()[0].1 - 6.5).abs() < 1e-9);
        let (recess, window) = (size_of(&front.pockets()[0].0), size_of(&front.cuts()[0]));
        assert!(recess[0] > window[0] + 10.0 && recess[1] > window[1] + 10.0, "{recess:?} {window:?}");
    }

    #[test]
    fn a_plate_thicker_than_the_board_leaves_is_refused() {
        let board = Common::new(12.0, 6.0, 0.2);
        let mut values = Values::starting(SETTINGS);
        values.set(&SETTINGS[2], 12.0);
        assert!(matches!(MAKER.pieces(&values, &board), Err(MakerProblem::NoRoom { .. })));
    }
}
