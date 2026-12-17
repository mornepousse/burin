//! A board with a row of small hooks for keys: each hook is a board standing out of it, with a lip at
//! its end, held by a tab through a slot in the back.

use super::hanging::{Hanging, HANG_HOLE, HANG_SINK};
use super::hook_row::ribs_in_a_row;
use super::rib::Rib;
use super::room::cutter_fits;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// The holder's settings; lengths in mm. The arm is the part of a hook that sticks out, the lip the
/// part that rises at its end.
const SETTINGS: &[Setting] = &[
    Setting::count("hooks", "Hooks", 5, 1, 12),
    Setting::length("pitch", "Space from hook to hook", 35.0, 28.0, 120.0),
    Setting::length("reach", "Distance from the wall", 45.0, 25.0, 150.0),
    Setting::length("arm", "Thickness of the arm", 25.0, 12.0, 60.0),
    Setting::length("lip", "Height of the lip above the arm", 25.0, 8.0, 80.0),
    Setting::length("lip_width", "Width of the lip", 15.0, 10.0, 40.0),
    HANG_HOLE,
    HANG_SINK,
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "key_holder",
    family: Family::Wall,
    name: "Key Holder",
    about: "A board for the wall with a row of small hooks, each an arm with a lip at its end, for keys.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The back board and the hook.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let (reach, arm, lip, lip_width) = (values.get("reach"), values.get("arm"), values.get("lip"), values.get("lip_width"));
    cutter_fits("A notch", reach - lip_width, common)?;
    let body = vec![[0.0, 0.0], [reach, 0.0], [reach, arm + lip], [reach - lip_width, arm + lip], [reach - lip_width, arm], [0.0, arm]];
    let hook = Rib::new("Hook", body);
    ribs_in_a_row(&hook, values.count("hooks"), values.get("pitch"), &Hanging::of(values), common)
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, named};
    use super::*;

    #[test]
    fn it_makes_a_hook_for_each_of_five_keys() {
        let pieces = built(&MAKER, &[]).unwrap();
        assert_eq!(named(&pieces, "Hook").count(), 5);
        assert_eq!(named(&pieces, "Back").cuts().len(), 5);
    }

    #[test]
    fn the_back_is_as_wide_as_the_row_of_hooks_and_a_side_each_end() {
        let pieces = built(&MAKER, &[("hooks", 3.0), ("pitch", 40.0)]).unwrap();
        assert_eq!(named(&pieces, "Back").size()[0], 2.0 * 40.0 + 18.2 + 2.0 * 25.0);
    }

    #[test]
    fn a_hook_is_as_far_from_the_wall_as_asked_plus_the_tab() {
        let pieces = built(&MAKER, &[("reach", 60.0), ("arm", 30.0), ("lip", 20.0)]).unwrap();
        assert_eq!(named(&pieces, "Hook").size(), [60.0 + 18.0, 50.0]);
    }

    #[test]
    fn hooks_nearer_than_their_slots_allow_are_refused() {
        let board = Common::new(30.0, 6.0, 0.2);
        let values = Values::starting(SETTINGS);
        assert!(matches!(MAKER.pieces(&values, &board), Err(MakerProblem::NoRoom { .. })));
    }
}
