//! A shelf on the wall with slots open at its front, for tools that hang by a shank or a handle: the
//! shelf is held by a tab through a slot in the back board.

use super::back::{level, Back};
use super::hanging::{Hanging, HANG_HOLE, HANG_SINK};
use super::room::cutter_fits;
use super::shelf::{blank, slots};
use crate::makers::storage::tabbed::Side;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// The board left behind the end of the slots, in mm.
const BEHIND: f64 = 25.0;

/// The holder's settings; lengths in mm.
const SETTINGS: &[Setting] = &[
    Setting::count("slots", "Slots", 5, 2, 12),
    Setting::length("slot_width", "Width of a slot", 10.0, 8.75, 40.0),
    Setting::length("slot_depth", "Depth of a slot", 60.0, 15.0, 250.0),
    Setting::length("gap", "Board between slots", 20.0, 10.0, 80.0),
    HANG_HOLE,
    HANG_SINK,
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "slotted_holder",
    family: Family::Wall,
    name: "Slotted Holder",
    about: "A shelf for the wall with slots open at its front, for saws, brushes and tools that hang by their handles.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The back and the shelf with its slots.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let (slot_width, slot_depth, gap) = (values.get("slot_width"), values.get("slot_depth"), values.get("gap"));
    let count = values.count("slots");
    cutter_fits("A slot", slot_width, common)?;
    let width = count as f64 * slot_width + (count + 1) as f64 * gap;
    let depth = slot_depth + BEHIND;
    let mut shelf = blank(width, depth, common);
    for k in 0..count {
        let from = gap + k as f64 * (slot_width + gap);
        shelf = shelf.notch(Side::Bottom, from, from + slot_width, slot_depth);
    }
    let back = Back::new(width, common.thickness()).with_cuts(slots(width, &[level(0.0)], common)).piece(&Hanging::of(values), common)?;
    Ok(vec![back, Piece::new("Shelf", shelf.outline(common.relief()))])
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, built_with_cutter, named};
    use super::*;

    #[test]
    fn the_shelf_is_as_wide_as_its_slots_and_the_board_between_them() {
        let pieces = built(&MAKER, &[("slots", 4.0), ("slot_width", 12.0), ("gap", 15.0)]).unwrap();
        assert_eq!(named(&pieces, "Shelf").size()[0], 4.0 * 12.0 + 5.0 * 15.0);
    }

    #[test]
    fn each_slot_is_cut_into_the_front_edge() {
        let pieces = built(&MAKER, &[]).unwrap();
        let outline = named(&pieces, "Shelf").outline();
        // The front edge, along y = 0, is broken by a notch for each of the five slots: six stretches of it.
        let on_front = outline.iter().filter(|p| p[1] < 1e-9).count();
        assert_eq!(on_front, 2 * 6, "{on_front}");
    }

    #[test]
    fn a_slot_narrower_than_the_cutter_is_refused() {
        let refused = built_with_cutter(&MAKER, &[("slot_width", 8.75)], 12.0);
        assert!(matches!(refused, Err(MakerProblem::NarrowerThanCutter { what: "A slot", .. })), "{refused:?}");
    }
}
