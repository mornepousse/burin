//! Two shelves one above the other on the wall, with matching rectangular holes, so that chisels, files and
//! screwdrivers stand upright in them. Each shelf is held by a tab through a slot in the back.

use super::back::{level, Back};
use super::hanging::{Hanging, HANG_HOLE, HANG_SINK};
use super::room::hole_for_tool;
use super::shelf::{blank, slots};
use crate::makers::storage::slot::slot;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// The relief at a hole's corners: none, the hole is made bigger so that the cutter's round corners leave room.
const NO_RELIEF: f64 = 0.0;
/// The board left between a hole and the front of a shelf or the back, in mm.
const EDGE: f64 = 10.0;

/// The holder's settings; lengths in mm. The tool's width and thickness are those of its blade.
const SETTINGS: &[Setting] = &[
    Setting::count("tools", "Tools", 5, 2, 12),
    Setting::length("tool_width", "Width of a tool", 20.0, 6.0, 80.0),
    Setting::length("tool_thickness", "Thickness of a tool", 8.0, 4.25, 30.0),
    Setting::length("gap", "Board between tools", 12.0, 8.0, 60.0),
    Setting::length("depth", "Depth of a shelf", 50.0, 30.0, 200.0),
    Setting::length("space", "Space between the two shelves", 80.0, 30.0, 300.0),
    HANG_HOLE,
    HANG_SINK,
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "chisel_holder",
    family: Family::Wall,
    name: "Chisel Holder",
    about: "Two shelves on the wall with matching rectangular holes, for chisels, files and screwdrivers to stand in.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The back and the shelf, made twice.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let t = common.thickness();
    let [tool_width, tool_thickness] = hole_for_tool([values.get("tool_width"), values.get("tool_thickness")], common);
    let (gap, depth, space) = (values.get("gap"), values.get("depth"), values.get("space"));
    let count = values.count("tools");
    if depth < tool_thickness + 2.0 * EDGE {
        return Err(MakerProblem::NoRoom { what: "The shelf is too shallow for the tools" });
    }
    let width = count as f64 * tool_width + (count + 1) as f64 * gap;
    let levels = [level(0.0), level(t + space)];
    let back = Back::new(width, 2.0 * t + space).with_cuts(slots(width, &levels, common)).piece(&Hanging::of(values), common)?;
    let mut shelf = Piece::new("Shelf", blank(width, depth, common).outline(common.relief()));
    for k in 0..count {
        let centre = [gap + tool_width / 2.0 + k as f64 * (tool_width + gap), depth / 2.0];
        shelf = shelf.with_cut(slot(centre, [tool_width, tool_thickness], NO_RELIEF));
    }
    Ok(vec![back, shelf.copies(2)])
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, built_with_cutter, named, size_of, tool_seats};
    use super::*;

    #[test]
    fn both_shelves_have_a_hole_for_every_tool() {
        let pieces = built(&MAKER, &[("tools", 4.0)]).unwrap();
        let shelf = named(&pieces, "Shelf");
        assert_eq!(shelf.count(), 2);
        assert_eq!(shelf.cuts().len(), 4);
        assert_eq!(named(&pieces, "Back").cuts().len(), 2);
    }

    #[test]
    fn the_shelves_are_wide_enough_for_the_tools_and_the_board_between() {
        let pieces = built(&MAKER, &[("tools", 3.0), ("tool_width", 25.0), ("gap", 10.0)]).unwrap();
        let hole = hole_for_tool([25.0, 8.0], &Common::new(18.0, 6.0, 0.2));
        assert_eq!(named(&pieces, "Shelf").size()[0], 3.0 * hole[0] + 4.0 * 10.0);
    }

    #[test]
    fn a_tool_thinner_than_the_cutter_is_refused() {
        let refused = built_with_cutter(&MAKER, &[("tool_thickness", 4.25)], 8.0);
        assert!(matches!(refused, Err(MakerProblem::NarrowerThanCutter { .. })), "{refused:?}");
    }

    #[test]
    fn a_square_tool_of_the_size_asked_seats_in_its_hole_with_a_small_and_a_big_cutter() {
        for cutter in [6.0, 12.0] {
            let changes = [("tool_width", 30.0), ("tool_thickness", 20.0)];
            let pieces = built_with_cutter(&MAKER, &changes, cutter).unwrap();
            let hole = size_of(&named(&pieces, "Shelf").cuts()[0]);
            assert!(tool_seats(hole, [30.0, 20.0], cutter / 2.0), "cutter {cutter}: hole {hole:?}");
        }
    }
}
