//! A bin to hang on the wall, open at the top: a floor, a front, a back and two sides jointed with
//! fingers, the back with two screw holes near its top. With the level top, an identical bin can
//! stand on this one.

use super::hanging::{Hanging, HANG_HOLE, HANG_SINK};
use crate::boxes::edge::{Edge, EdgeSide};
use crate::boxes::BoxSpec;
use crate::makers::handles::handled;
use crate::makers::joints::{board_fits, fingered, gaps_fit, jointed};
use crate::makers::stackable::walled;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// How wide a finger is, in boards: as near as the number of fingers lets it be.
const FINGER_BOARDS: f64 = 3.0;

/// The bin's settings; lengths in mm, the outside of the bin.
const SETTINGS: &[Setting] = &[
    Setting::length("width", "Width", 160.0, 96.0, 800.0),
    Setting::length("depth", "Depth", 120.0, 68.0, 500.0),
    Setting::length("height", "Height", 120.0, 68.0, 500.0),
    HANG_HOLE,
    HANG_SINK,
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "wall_bin",
    family: Family::Wall,
    name: "Wall Bin",
    about: "An open bin to screw to the wall for screws, brushes or tools; its level top lets a second one stand on it.",
    settings: SETTINGS,
    joints: Joints::FingersAndHandles,
    stackable: true,
    assembly: Assembly::glued(),
    build,
};

/// An edge `length` long with fingers about three boards wide.
fn fingers(length: f64, common: &Common) -> Result<Edge, MakerProblem> {
    let t = common.thickness();
    fingered(length, common, BoxSpec::fingers_near(length, t, FINGER_BOARDS * t))
}

/// The floor, the front, the back with its screw holes, and the two sides.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let t = common.thickness();
    let (w, d, h) = (values.get("width"), values.get("depth"), values.get("height"));
    board_fits(&[w, d, h], common)?;
    let (x, y, z) = (fingers(w, common)?, fingers(d, common)?, fingers(h, common)?);
    gaps_fit(&[x, y, z], common)?;
    let (keeps, gives) = (EdgeSide::Keeps, EdgeSide::Gives);
    let open = |length: f64| Edge::plain(length, t);
    let floor = [x.side(gives), y.side(keeps), x.side(gives), y.side(keeps)];
    let wall = [x.side(keeps), z.side(keeps), open(w), z.side(keeps)];
    let side = [y.side(gives), z.side(gives), open(d), z.side(gives)];
    let back = walled("Back", &wall, common)?;
    let back = Hanging::of(values).on_back(back, [w, h], t, common)?;
    let front = handled(walled("Front", &wall, common)?, common)?;
    Ok(vec![jointed("Floor", &floor, common), front, back, walled("Side", &side, common)?.copies(2)])
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, named};
    use super::*;
    use crate::makers::tests::fingers::{fingers_at, interlock};
    use crate::makers::SettingKind;

    #[test]
    fn it_has_a_floor_a_front_a_back_and_two_sides() {
        let pieces = built(&MAKER, &[]).unwrap();
        let names: Vec<_> = pieces.iter().map(Piece::name).collect();
        assert_eq!(names, ["Floor", "Front", "Back", "Side"]);
        assert_eq!(named(&pieces, "Side").count(), 2);
    }

    #[test]
    fn only_the_back_has_the_hanging_holes() {
        let pieces = built(&MAKER, &[]).unwrap();
        assert_eq!(named(&pieces, "Back").drills().len(), 2);
        assert!(named(&pieces, "Front").drills().is_empty());
    }

    #[test]
    fn the_back_and_the_side_interlock_along_their_joint() {
        let pieces = built(&MAKER, &[("depth", 300.0), ("height", 300.0)]).unwrap();
        let back = fingers_at(named(&pieces, "Back").outline(), 0, 0.0);
        let side = fingers_at(named(&pieces, "Side").outline(), 0, 300.0);
        interlock(&back, &side, [0.0, 300.0], 0.2);
    }

    #[test]
    fn the_smallest_value_of_every_length_builds_at_the_others_start() {
        for setting in SETTINGS {
            let SettingKind::Length { min, .. } = *setting.kind() else { continue };
            let pieces = built(&MAKER, &[(setting.key(), min)]);
            assert!(pieces.is_ok(), "{} at {min}: {pieces:?}", setting.key());
        }
    }

    #[test]
    fn a_bin_too_narrow_for_its_board_to_hang_is_refused() {
        // On a thick board the narrowest bin leaves less than the hanging holes need between its edges.
        let mut values = Values::starting(SETTINGS);
        values.set(&SETTINGS[0], 96.0);
        let refused = MAKER.pieces(&values, &Common::new(30.0, 6.0, 0.2));
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }
}
