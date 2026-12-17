//! A crate: a box open at the top with a hand hole in each end, and feet and recesses so that crates stack, one on
//! the other, without sliding.

use crate::makers::handles::handled;
use crate::makers::home::carcass::Carcass;
use crate::makers::joints::jointed;
use crate::makers::stackable::walled;
use crate::makers::{Assembly, Common, Family, Handle, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// The crate's settings; lengths in mm, the outside of its walls. The hand holes are in the two ends, the walls across
/// the width.
const SETTINGS: &[Setting] = &[
    Setting::length("length", "Length", 360.0, 150.0, 1500.0),
    Setting::length("width", "Width", 260.0, 230.0, 1000.0),
    Setting::length("height", "Height", 150.0, 120.0, 600.0),
    Setting::check("stackable", "Feet and recesses, so crates stack", true),
    Setting::check("hand_holes", "Hand holes in the ends", true),
    Setting::length("hole_width", "Width of a hand hole", 90.0, 40.0, 300.0),
    Setting::length("hole_height", "Height of a hand hole", 28.0, 20.0, 100.0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "stackable_crate",
    family: Family::Boxes,
    name: "Stackable Crate",
    about: "A box open at the top, with a hand hole in each end and feet that drop into the recesses of the crate below.",
    settings: SETTINGS,
    joints: Joints::FingersAndHandles,
    stackable: true,
    build,
};

/// The floor, the two long walls and the two ends, which take the handles.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let common = crate_assembly(values, common);
    // The carcass is drawn across the width: the walls across it are the ends, which keep the corners, and so have
    // their feet next to the corners and a long level top between them for the hand hole.
    let carcass = Carcass::new([values.get("width"), values.get("length"), values.get("height")], true, &common)?;
    let end = handled(walled("End", &carcass.wall(), &common)?, &common)?;
    Ok(vec![jointed("Floor", &carcass.floor(), &common), walled("Long Wall", &carcass.side(), &common)?.copies(2), end.copies(2)])
}

/// The assembly the crate is made with: stacking when the crate says so, and its own hand holes unless the assembly
/// already chose a handle.
fn crate_assembly(values: &Values, common: &Common) -> Common {
    let mut assembly: Assembly = *common.assembly();
    if values.on("stackable") {
        assembly = assembly.with_stackable(true);
    }
    if assembly.handle() == Handle::None && values.on("hand_holes") {
        assembly = assembly.with_handle(Handle::HandHole { width: values.get("hole_width"), height: values.get("hole_height") });
    }
    common.with_assembly(assembly)
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, named, size_of};
    use super::*;
    use crate::makers::find;

    #[test]
    fn it_is_in_the_catalogue() {
        let maker = find("stackable_crate").unwrap();
        assert!(maker.family == Family::Boxes && maker.stackable && maker.joints.has_handles());
    }

    #[test]
    fn it_has_a_floor_two_long_walls_and_two_ends() {
        let pieces = built(&MAKER, &[]).unwrap();
        assert_eq!(pieces.iter().map(|p| (p.name(), p.count())).collect::<Vec<_>>(), [("Floor", 1), ("Long Wall", 2), ("End", 2)]);
    }

    #[test]
    fn the_hand_holes_are_in_the_ends_and_nowhere_else() {
        let pieces = built(&MAKER, &[]).unwrap();
        assert_eq!(named(&pieces, "End").cuts().len(), 1);
        assert!(named(&pieces, "Long Wall").cuts().is_empty() && named(&pieces, "Floor").cuts().is_empty());
        let hole = &named(&pieces, "End").cuts()[0];
        let [width, height] = size_of(hole);
        assert!((width - 90.0).abs() < 1e-6 && (height - 28.0).abs() < 1e-6, "{width} x {height}");
    }

    #[test]
    fn with_no_hand_holes_the_ends_are_plain() {
        let pieces = built(&MAKER, &[("hand_holes", 0.0)]).unwrap();
        assert!(named(&pieces, "End").cuts().is_empty());
    }

    #[test]
    fn the_handle_the_assembly_asks_for_is_used_instead_of_the_hand_holes() {
        let assembly = Assembly::glued().with_handle(Handle::Notch { width: 60.0, depth: 25.0 });
        let common = Common::new(18.0, 6.0, 0.2).with_assembly(assembly);
        let pieces = MAKER.pieces(&Values::starting(SETTINGS), &common).unwrap();
        assert!(named(&pieces, "End").cuts().is_empty(), "a notch is cut into the outline, not through the board");
        assert!(named(&pieces, "End").outline().len() > named(&built(&MAKER, &[("hand_holes", 0.0)]).unwrap(), "End").outline().len());
    }

    /// The lowest and the highest point of an outline, from the floor.
    fn low_and_high(piece: &Piece) -> (f64, f64) {
        let ys = piece.outline().iter().map(|p| p[1]);
        (ys.clone().fold(f64::MAX, f64::min), ys.fold(f64::MIN, f64::max))
    }

    #[test]
    fn stacked_the_walls_have_feet_under_the_floor_line_and_the_top_is_level() {
        let stacked = built(&MAKER, &[]).unwrap();
        let plain = built(&MAKER, &[("stackable", 0.0)]).unwrap();
        let (foot, top) = low_and_high(named(&stacked, "Long Wall"));
        assert!(foot < 0.0, "the feet hang below the board's floor line: {foot}");
        assert!((top - 150.0).abs() < 1e-9, "level at the height asked: {top}");
        assert_eq!(low_and_high(named(&plain, "Long Wall")).0, 0.0);
    }

    #[test]
    fn a_raised_handle_would_stick_up_over_the_recesses_and_is_refused() {
        let assembly = Assembly::glued().with_handle(Handle::Raised { width: 60.0, height: 24.0 });
        let common = Common::new(18.0, 6.0, 0.2).with_assembly(assembly);
        let refused = MAKER.pieces(&Values::starting(SETTINGS), &common);
        assert!(matches!(refused, Err(MakerProblem::RaisedHandleStacks)), "{refused:?}");
    }

    #[test]
    fn a_hand_hole_taller_than_the_end_has_room_for_is_refused_by_name() {
        let refused = built(&MAKER, &[("height", 100.0), ("hole_height", 100.0)]);
        assert!(matches!(refused, Err(MakerProblem::HandlesDontFit { .. })), "{refused:?}");
    }
}
