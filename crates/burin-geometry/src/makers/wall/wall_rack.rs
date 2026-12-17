//! Open shelves on the wall, each with a low lip along its front so things don't slide off. A shelf
//! is held by a tab through a slot in the back, its lip by two tabs through slots in the shelf.

use super::back::{level, Back};
use super::hanging::{Hanging, HANG_HOLE, HANG_SINK};
use super::shelf::{blank, slots};
use crate::makers::storage::slot::slot;
use crate::makers::storage::tabbed::{Side, Tabbed};
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// How far the lip stands back from the front edge of its shelf, in mm.
const LIP_INSET: f64 = 5.0;
/// The board left behind a lip's slot, in mm.
const BEHIND_LIP: f64 = 12.0;
/// The longest a lip's tab is, in mm.
const LONGEST_TAB: f64 = 60.0;

/// The rack's settings; lengths in mm. The space is the height between a shelf's top and the underside of the next.
const SETTINGS: &[Setting] = &[
    Setting::length("width", "Width", 300.0, 100.0, 1200.0),
    Setting::length("depth", "Depth of a shelf", 90.0, 40.0, 300.0),
    Setting::count("shelves", "Shelves", 3, 1, 8),
    Setting::length("space", "Space between shelves", 110.0, 40.0, 400.0),
    Setting::length("lip", "Height of the front lip", 25.0, 10.0, 100.0),
    HANG_HOLE,
    HANG_SINK,
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "wall_rack",
    family: Family::Wall,
    name: "Wall Rack",
    about: "Open shelves for the wall, each with a low lip along its front, for jars and small things.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The back, the shelves and their lips.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let (t, play) = (common.thickness(), common.play());
    let (width, depth, space, lip) = (values.get("width"), values.get("depth"), values.get("space"), values.get("lip"));
    let shelves = values.count("shelves");
    if lip >= space {
        return Err(MakerProblem::NoRoom { what: "The lip is taller than the space between shelves" });
    }
    if depth < LIP_INSET + t + play + BEHIND_LIP {
        return Err(MakerProblem::NoRoom { what: "The shelf is too shallow for its lip" });
    }
    let levels: Vec<f64> = (0..shelves).map(|k| level(k as f64 * (space + t))).collect();
    let back =
        Back::new(width, shelves as f64 * (space + t)).with_cuts(slots(width, &levels, common)).piece(&Hanging::of(values), common)?;
    let tab = (width / 4.0).min(LONGEST_TAB);
    let tab_places = [width / 4.0, 3.0 * width / 4.0];
    let lip_slots = tab_places.iter().map(|at| slot([*at, LIP_INSET + (t + play) / 2.0], [tab + play, t + play], common.relief()));
    let shelf = blank(width, depth, common);
    let shelf_piece = lip_slots.fold(Piece::new("Shelf", shelf.outline(common.relief())), |piece, cut| piece.with_cut(cut));
    let mut lip_board = Tabbed::new(width, lip);
    for at in tab_places {
        lip_board = lip_board.tab(Side::Bottom, at - tab / 2.0, at + tab / 2.0, t);
    }
    let lip_piece = Piece::new("Lip", lip_board.outline(common.relief()));
    Ok(vec![back, shelf_piece.copies(shelves), lip_piece.copies(shelves)])
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, named};
    use super::*;

    #[test]
    fn three_shelves_have_three_slots_and_three_lips() {
        let pieces = built(&MAKER, &[]).unwrap();
        assert_eq!(named(&pieces, "Back").cuts().len(), 3);
        assert_eq!(named(&pieces, "Shelf").count(), 3);
        assert_eq!(named(&pieces, "Lip").count(), 3);
    }

    #[test]
    fn the_back_is_tall_enough_for_every_shelf_and_the_space_above() {
        let pieces = built(&MAKER, &[("shelves", 2.0), ("space", 100.0)]).unwrap();
        assert_eq!(named(&pieces, "Back").size()[1], 15.0 + 2.0 * 118.0 + 30.0);
    }

    #[test]
    fn each_shelf_has_two_slots_for_its_lip() {
        let pieces = built(&MAKER, &[]).unwrap();
        assert_eq!(named(&pieces, "Shelf").cuts().len(), 2);
        assert_eq!(named(&pieces, "Lip").size()[0], 300.0);
    }

    #[test]
    fn a_lip_as_tall_as_the_space_is_refused() {
        let refused = built(&MAKER, &[("lip", 60.0), ("space", 50.0)]);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }
}
