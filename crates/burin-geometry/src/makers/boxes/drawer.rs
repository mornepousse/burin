//! A drawer and the case it slides in: a case open at the front, its walls jointed with fingers, and a drawer, a
//! box open at the top, that fits it with room to spare on every side.

use super::room::room_round;
use crate::boxes::edge::{Edge, EdgeSide};
use crate::makers::handles::handled;
use crate::makers::home::carcass::{fingers, Carcass};
use crate::makers::joints::{board_fits, gaps_fit, jointed};
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// The settings; lengths in mm, the outside of the case. The room is what is left between the drawer and the case on
/// every side; it is never less than the play of the joints.
const SETTINGS: &[Setting] = &[
    Setting::length("width", "Width", 200.0, 120.0, 1000.0),
    Setting::length("depth", "Depth", 200.0, 120.0, 1000.0),
    Setting::length("height", "Height", 150.0, 120.0, 600.0),
    Setting::length("room", "Room round the drawer", 0.5, 0.1, 3.0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "drawer",
    family: Family::Boxes,
    name: "Drawer and Case",
    about: "A case open at the front, and a drawer that slides into it, its front taking the handle.",
    settings: SETTINGS,
    joints: Joints::FingersAndHandles,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The case: a back, a top and a bottom, two sides; then the drawer.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let size = [values.get("width"), values.get("depth"), values.get("height")];
    let mut pieces = case(size, common)?;
    pieces.extend(drawer(drawer_size(size, values.get("room"), common), common)?);
    Ok(pieces)
}

/// The outside of the drawer: the inside of the case less the room on both sides of its width and height, and at
/// its back.
fn drawer_size(case: [f64; 3], room: f64, common: &Common) -> [f64; 3] {
    let (t, room) = (common.thickness(), room_round(room, common));
    [case[0] - 2.0 * t - 2.0 * room, case[1] - t - room, case[2] - 2.0 * t - 2.0 * room]
}

/// The case, open at the front. The back keeps the ends of all its edges; the top and the bottom, which are alike,
/// keep the ends of their sides' edges, and the sides give theirs.
fn case(size: [f64; 3], common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    board_fits(&size, common)?;
    let t = common.thickness();
    let (x, y, z) = (fingers(size[0], common)?, fingers(size[1], common)?, fingers(size[2], common)?);
    gaps_fit(&[x, y, z], common)?;
    let open = |e: Edge| Edge::plain(e.length(), t);
    let (keeps, gives) = (EdgeSide::Keeps, EdgeSide::Gives);
    let plate = [open(x), y.side(keeps), x.side(gives), y.side(keeps)];
    let back = [x.side(keeps), z.side(keeps), x.side(keeps), z.side(keeps)];
    let side = [y.side(gives), z.side(gives), y.side(gives), open(z)];
    Ok(vec![
        jointed("Case Plate", &plate, common).copies(2),
        jointed("Case Back", &back, common),
        jointed("Case Side", &side, common).copies(2),
    ])
}

/// The drawer: a floor, a back, a front with the handle, two sides.
fn drawer(size: [f64; 3], common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let carcass = Carcass::new(size, true, common)?;
    let front = handled(jointed("Drawer Front", &carcass.wall(), common), common)?;
    Ok(vec![
        jointed("Drawer Floor", &carcass.floor(), common),
        front,
        jointed("Drawer Back", &carcass.wall(), common),
        jointed("Drawer Side", &carcass.side(), common).copies(2),
    ])
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, named, size_of};
    use super::*;
    use crate::makers::tests::fingers::{fingers_at, interlock};
    use crate::makers::{find, Assembly, Handle};

    /// The play the tests leave in the joints, in mm.
    const PLAY: f64 = 0.2;

    #[test]
    fn it_is_in_the_catalogue() {
        assert!(find("drawer").is_some_and(|m| m.family == Family::Boxes));
    }

    #[test]
    fn it_makes_a_case_of_five_boards_and_a_drawer_of_five() {
        let pieces = built(&MAKER, &[]).unwrap();
        let case: usize = pieces.iter().filter(|p| p.name().starts_with("Case")).map(Piece::count).sum();
        let drawer: usize = pieces.iter().filter(|p| p.name().starts_with("Drawer")).map(Piece::count).sum();
        assert_eq!((case, drawer), (5, 5));
    }

    #[test]
    fn the_case_is_the_size_asked() {
        let pieces = built(&MAKER, &[]).unwrap();
        assert_eq!(size_of(named(&pieces, "Case Plate").outline()), [200.0, 200.0]);
        assert_eq!(size_of(named(&pieces, "Case Back").outline()), [200.0, 150.0]);
        assert_eq!(size_of(named(&pieces, "Case Side").outline()), [200.0, 150.0]);
    }

    /// The room between the drawer and the case on each side, from the pieces: the case's inside less the drawer.
    fn rooms(pieces: &[Piece], t: f64) -> [f64; 3] {
        let [case_width, case_depth] = size_of(named(pieces, "Case Plate").outline());
        let case_height = size_of(named(pieces, "Case Back").outline())[1];
        let [drawer_width, drawer_height] = size_of(named(pieces, "Drawer Front").outline());
        let drawer_depth = size_of(named(pieces, "Drawer Side").outline())[0];
        [(case_width - 2.0 * t - drawer_width) / 2.0, (case_height - 2.0 * t - drawer_height) / 2.0, case_depth - t - drawer_depth]
    }

    #[test]
    fn the_drawer_has_room_on_every_side() {
        let pieces = built(&MAKER, &[]).unwrap();
        for room in rooms(&pieces, 18.0) {
            assert!((room - 0.5).abs() < 1e-9, "{room}");
        }
    }

    #[test]
    fn the_room_is_never_less_than_the_play_of_the_joints() {
        let pieces = built(&MAKER, &[("room", 0.1)]).unwrap();
        for room in rooms(&pieces, 18.0) {
            assert!(room >= PLAY - 1e-9 && (room - PLAY).abs() < 1e-9, "{room}");
        }
    }

    #[test]
    fn the_drawer_slides_in_for_any_size_that_builds() {
        for (width, depth, height) in [(120.0, 120.0, 120.0), (300.0, 250.0, 200.0), (1000.0, 1000.0, 600.0)] {
            let pieces = built(&MAKER, &[("width", width), ("depth", depth), ("height", height)]).unwrap();
            for room in rooms(&pieces, 18.0) {
                assert!(room >= PLAY - 1e-9, "{room}");
            }
        }
    }

    #[test]
    fn the_case_plates_and_the_back_have_fingers_facing() {
        let pieces = built(&MAKER, &[("width", 300.0)]).unwrap();
        let (plate, back) = (named(&pieces, "Case Plate"), named(&pieces, "Case Back"));
        // The back's bottom edge and the plate's back edge.
        interlock(&fingers_at(back.outline(), 1, 0.0), &fingers_at(plate.outline(), 1, 200.0), [0.0, 300.0], PLAY);
    }

    #[test]
    fn the_sides_of_the_case_meet_the_plates_and_the_back_fingers_facing() {
        let pieces = built(&MAKER, &[("depth", 300.0), ("height", 300.0)]).unwrap();
        let (plate, side, back) = (named(&pieces, "Case Plate"), named(&pieces, "Case Side"), named(&pieces, "Case Back"));
        interlock(&fingers_at(side.outline(), 1, 0.0), &fingers_at(plate.outline(), 0, 0.0), [0.0, 300.0 - 18.0], PLAY);
        interlock(&fingers_at(side.outline(), 0, 300.0), &fingers_at(back.outline(), 0, 0.0), [0.0, 300.0], PLAY);
    }

    #[test]
    fn the_handle_goes_on_the_front_of_the_drawer_only() {
        let assembly = Assembly::glued().with_handle(Handle::HandHole { width: 60.0, height: 24.0 });
        let common = Common::new(18.0, 6.0, PLAY).with_assembly(assembly);
        let pieces = MAKER.pieces(&Values::starting(SETTINGS), &common).unwrap();
        assert_eq!(named(&pieces, "Drawer Front").cuts().len(), 1);
        assert!(named(&pieces, "Drawer Back").cuts().is_empty());
        assert!(named(&pieces, "Case Back").cuts().is_empty());
    }

    #[test]
    fn a_board_too_thick_for_the_case_is_refused() {
        let refused = MAKER.pieces(&Values::starting(SETTINGS), &Common::new(70.0, 6.0, PLAY));
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }
}
