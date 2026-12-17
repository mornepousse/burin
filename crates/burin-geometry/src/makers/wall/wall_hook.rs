//! Hooks for coats and bags: each is a thick arm sloping up from the wall to a lip, held by a tab
//! through a slot in a board hung on the wall.

use super::hanging::{Hanging, HANG_HOLE, HANG_SINK};
use super::hook_row::ribs_in_a_row;
use super::rib::Rib;
use super::room::cutter_fits;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// The thinnest the arm may be where its lip starts, in mm.
const THINNEST_ARM: f64 = 10.0;

/// The hooks' settings; lengths in mm. The arm's height at the wall is its top at the wall; its underside rises by the slope.
const SETTINGS: &[Setting] = &[
    Setting::count("hooks", "Hooks", 2, 1, 6),
    Setting::length("pitch", "Space from hook to hook", 100.0, 60.0, 300.0),
    Setting::length("reach", "Distance from the wall", 90.0, 40.0, 250.0),
    Setting::length("arm", "Height of the arm at the wall", 45.0, 24.75, 120.0),
    Setting::length("slope", "How much the arm's underside rises", 20.0, 5.0, 80.0),
    Setting::length("lip", "Height of the lip above the arm", 40.0, 15.0, 120.0),
    Setting::length("lip_width", "Width of the lip", 24.0, 12.0, 60.0),
    HANG_HOLE,
    HANG_SINK,
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "wall_hook",
    family: Family::Wall,
    name: "Wall Hook",
    about: "A board for the wall with a few strong hooks for coats and bags: an arm sloping up to a lip.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The back board and the hook.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let (reach, arm, slope, lip) = (values.get("reach"), values.get("arm"), values.get("slope"), values.get("lip"));
    let lip_width = values.get("lip_width");
    cutter_fits("A notch", reach - lip_width, common)?;
    let thickness_at_lip = arm - slope * (reach - lip_width) / reach;
    if thickness_at_lip < THINNEST_ARM {
        return Err(MakerProblem::NoRoom { what: "The arm is too thin where its lip starts" });
    }
    let body = vec![[0.0, 0.0], [reach, slope], [reach, arm + lip], [reach - lip_width, arm + lip], [reach - lip_width, arm], [0.0, arm]];
    let hook = Rib::new("Hook", body);
    ribs_in_a_row(&hook, values.count("hooks"), values.get("pitch"), &Hanging::of(values), common)
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, named};
    use super::*;

    #[test]
    fn it_makes_the_hooks_asked() {
        let pieces = built(&MAKER, &[("hooks", 3.0)]).unwrap();
        assert_eq!(named(&pieces, "Hook").count(), 3);
        assert_eq!(named(&pieces, "Back").cuts().len(), 3);
    }

    #[test]
    fn the_underside_of_the_arm_slopes_up_to_the_lip() {
        let pieces = built(&MAKER, &[("slope", 25.0), ("reach", 100.0)]).unwrap();
        let outline = named(&pieces, "Hook").outline();
        let lowest_at_the_wall = outline.iter().filter(|p| (p[0] - 18.0).abs() < 1e-6).map(|p| p[1]).fold(f64::MAX, f64::min);
        let lowest_at_the_end = outline.iter().filter(|p| (p[0] - 118.0).abs() < 1e-6).map(|p| p[1]).fold(f64::MAX, f64::min);
        assert!((lowest_at_the_end - lowest_at_the_wall - 25.0).abs() < 1e-6, "{lowest_at_the_wall} {lowest_at_the_end}");
    }

    #[test]
    fn an_arm_too_thin_at_its_lip_is_refused() {
        let refused = built(&MAKER, &[("arm", 20.0), ("slope", 80.0)]);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }
}
