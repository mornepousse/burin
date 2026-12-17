//! A rack for tins: shelves as far apart as a tin is tall, wide enough for a row of tins side by side and
//! as many rows deep as asked, open at the front.

use super::cabinet::Cabinet;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// How much room is left round each tin, in mm.
const TIN_ROOM: f64 = 4.0;

/// The rack's settings; lengths in mm.
const SETTINGS: &[Setting] = &[
    Setting::length("tin", "Tin diameter", 75.0, 25.0, 300.0),
    Setting::length("tin_height", "Tin height", 110.0, 20.0, 400.0),
    Setting::count("across", "Tins across a shelf", 4, 1, 12),
    Setting::count("deep", "Tins deep", 2, 1, 6),
    Setting::count("shelves", "Shelves", 3, 1, 8),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "can_rack",
    family: Family::Storage,
    name: "Tin Rack",
    about: "A rack for round tins: shelves for rows of tins side by side, as many deep as asked, open at the front.",
    settings: SETTINGS,
    joints: Joints::Fingers,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The floor, the sides, the back and the shelves.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let t = common.thickness();
    let each = values.get("tin") + TIN_ROOM;
    let width = values.count("across") as f64 * each + 2.0 * t;
    let depth = values.count("deep") as f64 * each + t;
    let space = values.get("tin_height") + TIN_ROOM;
    Cabinet::new(width, depth, values.count("shelves"), space).pieces(common)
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
    fn a_shelf_holds_the_tins_across_and_deep() {
        let pieces = made(&[("tin", 70.0), ("across", 3.0), ("deep", 2.0)]).unwrap();
        let shelf = named(&pieces, "Shelf");
        assert_eq!(shelf.size(), [3.0 * 74.0 + 36.0, 2.0 * 74.0 + 18.0]);
    }

    #[test]
    fn the_shelves_are_a_tin_and_a_little_apart() {
        let pieces = made(&[("tin_height", 100.0), ("shelves", 2.0)]).unwrap();
        assert_eq!(named(&pieces, "Back").size()[1], 18.0 + 2.0 * 104.0 + 18.0);
        assert_eq!(named(&pieces, "Shelf").count(), 1);
    }
}
