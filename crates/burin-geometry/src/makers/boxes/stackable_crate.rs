//! A crate: a box open at the top with a hand hole in each end, and feet and recesses so that crates stack, one on
//! the other, without sliding.

use crate::makers::handles::handled;
use crate::makers::home::carcass::Carcass;
use crate::makers::joints::jointed;
use crate::makers::stackable::walled;
use crate::makers::{Assembly, Common, Family, Handle, Joints, Maker, MakerProblem, Piece, Setting, Values, FIRST_HAND_HOLE_MM};

/// The crate's settings; lengths in mm, the outside of its walls. The hand holes are in the two ends, the walls across
/// the width; they and the feet come from the Assembly, which starts stacked with hand holes.
const SETTINGS: &[Setting] = &[
    Setting::length("length", "Length", 360.0, 150.0, 1500.0),
    Setting::length("width", "Width", 260.0, 230.0, 1000.0),
    Setting::length("height", "Height", 150.0, 120.0, 600.0),
];

/// The Assembly a crate starts with: feet and recesses, and a hand hole in each end.
const STACKED_WITH_HAND_HOLES: Assembly =
    Assembly::glued().with_stackable(true).with_handle(Handle::HandHole { width: FIRST_HAND_HOLE_MM[0], height: FIRST_HAND_HOLE_MM[1] });

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "stackable_crate",
    family: Family::Boxes,
    name: "Stackable Crate",
    about: "A box open at the top, with a hand hole in each end and feet that drop into the recesses of the crate below.",
    settings: SETTINGS,
    joints: Joints::FingersAndHandles,
    stackable: true,
    assembly: STACKED_WITH_HAND_HOLES,
    build,
};

/// The floor, the two long walls and the two ends, which take the handles.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    // The carcass is drawn across the width: the walls across it are the ends, which keep the corners, and so have
    // their feet next to the corners and a long level top between them for the hand hole.
    let carcass = Carcass::new([values.get("width"), values.get("length"), values.get("height")], true, common)?;
    let end = handled(walled("End", &carcass.wall(), common)?, common)?;
    Ok(vec![jointed("Floor", &carcass.floor(), common), walled("Long Wall", &carcass.side(), common)?.copies(2), end.copies(2)])
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, named, size_of};
    use super::*;
    use crate::makers::find;

    /// The pieces of the crate at its start values, put together as `assembly` says: 18 mm board, 6 mm cutter.
    fn assembled(assembly: Assembly) -> Result<Vec<Piece>, MakerProblem> {
        MAKER.pieces(&Values::starting(SETTINGS), &Common::new(18.0, 6.0, 0.2).with_assembly(assembly))
    }

    /// The lowest and the highest point of an outline, from the floor.
    fn low_and_high(piece: &Piece) -> (f64, f64) {
        let ys = piece.outline().iter().map(|p| p[1]);
        (ys.clone().fold(f64::MAX, f64::min), ys.fold(f64::MIN, f64::max))
    }

    #[test]
    fn it_is_in_the_catalogue() {
        let maker = find("stackable_crate").unwrap();
        assert!(maker.family == Family::Boxes && maker.stackable && maker.joints.has_handles());
    }

    #[test]
    fn its_own_settings_repeat_no_assembly_option() {
        let keys: Vec<&str> = SETTINGS.iter().map(|s| s.key()).collect();
        assert_eq!(keys, ["length", "width", "height"]);
    }

    #[test]
    fn it_has_a_floor_two_long_walls_and_two_ends() {
        let pieces = built(&MAKER, &[]).unwrap();
        assert_eq!(pieces.iter().map(|p| (p.name(), p.count())).collect::<Vec<_>>(), [("Floor", 1), ("Long Wall", 2), ("End", 2)]);
    }

    #[test]
    fn at_its_start_it_has_feet_and_recesses_and_a_hand_hole_in_each_end_and_nowhere_else() {
        let pieces = assembled(MAKER.assembly).unwrap();
        assert_eq!(named(&pieces, "End").cuts().len(), 1);
        assert!(named(&pieces, "Long Wall").cuts().is_empty() && named(&pieces, "Floor").cuts().is_empty());
        let [width, height] = size_of(&named(&pieces, "End").cuts()[0]);
        assert!((width - 90.0).abs() < 1e-6 && (height - 28.0).abs() < 1e-6, "{width} x {height}");
        let (foot, top) = low_and_high(named(&pieces, "Long Wall"));
        assert!(foot < 0.0, "the feet hang below the board's floor line: {foot}");
        assert!((top - 150.0).abs() < 1e-9, "level at the height asked: {top}");
    }

    #[test]
    fn no_handle_in_the_assembly_leaves_the_ends_plain() {
        let pieces = assembled(MAKER.assembly.with_handle(Handle::None)).unwrap();
        assert!(named(&pieces, "End").cuts().is_empty());
        assert!(low_and_high(named(&pieces, "Long Wall")).0 < 0.0, "still stacked");
    }

    #[test]
    fn unticking_stackable_takes_the_feet_off() {
        let pieces = assembled(MAKER.assembly.with_stackable(false)).unwrap();
        assert_eq!(low_and_high(named(&pieces, "Long Wall")).0, 0.0);
        assert_eq!(named(&pieces, "End").cuts().len(), 1, "the hand holes stay");
    }

    #[test]
    fn a_notch_from_the_assembly_is_cut_into_the_ends() {
        let pieces = assembled(MAKER.assembly.with_handle(Handle::Notch { width: 60.0, depth: 25.0 })).unwrap();
        let plain = assembled(MAKER.assembly.with_handle(Handle::None)).unwrap();
        assert!(named(&pieces, "End").cuts().is_empty(), "a notch is cut into the outline, not through the board");
        assert!(named(&pieces, "End").outline().len() > named(&plain, "End").outline().len());
    }

    #[test]
    fn a_raised_handle_is_refused_while_stacked_and_made_once_stackable_is_unticked() {
        let raised = MAKER.assembly.with_handle(Handle::Raised { width: 60.0, height: 24.0 });
        let refused = assembled(raised);
        assert!(matches!(refused, Err(MakerProblem::RaisedHandleStacks)), "{refused:?}");
        // The advice of the refusal works: the Assembly's Stackable box is the one that stacks the crate.
        assert!(assembled(raised.with_stackable(false)).is_ok());
    }

    #[test]
    fn a_hand_hole_taller_than_the_end_has_room_for_is_refused_by_name() {
        let tall = MAKER.assembly.with_handle(Handle::HandHole { width: 90.0, height: 100.0 });
        let mut values = Values::starting(SETTINGS);
        values.set(&SETTINGS[2], 120.0);
        let refused = MAKER.pieces(&values, &Common::new(18.0, 6.0, 0.2).with_assembly(tall));
        assert!(matches!(refused, Err(MakerProblem::HandlesDontFit { .. })), "{refused:?}");
    }
}
