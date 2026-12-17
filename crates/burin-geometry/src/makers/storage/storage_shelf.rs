//! A shelf unit: a floor, two sides and a back with level shelves between, open at the front, for boxes,
//! trays and bins to slide into. Each shelf is held by tabs through slots in the sides and the back.

use super::cabinet::Cabinet;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// The unit's settings; lengths in mm. The space is the height of each compartment inside.
const SETTINGS: &[Setting] = &[
    Setting::length("width", "Width", 300.0, 80.0, 2000.0),
    Setting::length("depth", "Depth", 200.0, 80.0, 1000.0),
    Setting::count("compartments", "Compartments", 3, 1, 10),
    Setting::length("space", "Height of a compartment", 80.0, 30.0, 600.0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "storage_shelf",
    family: Family::Storage,
    name: "Storage Shelf",
    about: "A shelf unit open at the front, with level shelves between its sides, for boxes and trays to slide into.",
    settings: SETTINGS,
    joints: Joints::Fingers,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The floor, the sides, the back and the shelves.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    Cabinet::new(values.get("width"), values.get("depth"), values.count("compartments"), values.get("space")).pieces(common)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn common() -> Common {
        Common::new(18.0, 6.0, 0.2)
    }

    /// The pieces for these values at their start but for `changes`.
    fn made(changes: &[(&str, f64)]) -> Result<Vec<Piece>, MakerProblem> {
        let mut values = Values::starting(SETTINGS);
        for (key, v) in changes {
            values.set(SETTINGS.iter().find(|s| s.key() == *key).unwrap(), *v);
        }
        MAKER.pieces(&values, &common())
    }

    fn named<'a>(pieces: &'a [Piece], name: &str) -> &'a Piece {
        pieces.iter().find(|p| p.name() == name).unwrap()
    }

    #[test]
    fn three_compartments_need_two_shelves() {
        let pieces = made(&[]).unwrap();
        assert_eq!(named(&pieces, "Shelf").count(), 2);
        assert_eq!(named(&pieces, "Back").cuts().len(), 2);
        assert_eq!(named(&pieces, "Side").cuts().len(), 2);
        assert!(pieces.iter().all(|p| p.name() != "Front"));
    }

    #[test]
    fn the_unit_is_as_tall_as_its_compartments_and_boards() {
        let pieces = made(&[("compartments", 4.0), ("space", 70.0)]).unwrap();
        assert_eq!(named(&pieces, "Back").size()[1], 18.0 + 4.0 * 70.0 + 3.0 * 18.0);
    }

    #[test]
    fn a_shelf_reaches_the_outside_of_the_sides_and_the_back_but_not_the_front() {
        let pieces = made(&[]).unwrap();
        let shelf = named(&pieces, "Shelf");
        assert_eq!(shelf.size(), [300.0, 200.0]);
    }

    #[test]
    fn one_compartment_is_just_a_box_with_no_shelves() {
        let pieces = made(&[("compartments", 1.0)]).unwrap();
        assert!(pieces.iter().all(|p| p.name() != "Shelf"));
    }

    #[test]
    fn each_slot_is_a_board_tall_with_the_play_and_a_third_of_the_depth_long() {
        let pieces = made(&[]).unwrap();
        let slot = &named(&pieces, "Side").cuts()[0];
        let (lo, hi) = slot
            .iter()
            .fold(([f64::MAX; 2], [f64::MIN; 2]), |(lo, hi), p| ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])]));
        // The reliefs at the corners reach a little past the slot itself.
        assert!((hi[1] - lo[1] - 18.2).abs() < 2.0, "{lo:?} {hi:?}");
        assert!((hi[0] - lo[0] - (182.0 / 3.0 + 0.2)).abs() < 2.0, "{lo:?} {hi:?}");
    }
}
