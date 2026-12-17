//! A holder for piles of cards or notes standing side by side, open at the front, high at the back and
//! lower at the front. The dividers go into slots in the floor and in the back.

use super::row_tray::RowTray;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// The holder's settings; lengths in mm. The width of a compartment is inside, between its dividers.
const SETTINGS: &[Setting] = &[
    Setting::count("compartments", "Compartments", 3, 1, 12),
    Setting::length("each", "Width of a compartment", 68.0, 20.0, 400.0),
    Setting::length("depth", "Depth", 100.0, 40.0, 600.0),
    Setting::length("height", "Back height", 90.0, 40.0, 400.0),
    Setting::length("front_height", "Front height", 40.0, 20.0, 400.0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "card_holder",
    family: Family::Storage,
    name: "Card Holder",
    about: "A shelf for piles of cards or notes side by side: open at the front, its sides sloping down from the back.",
    settings: SETTINGS,
    joints: Joints::FingersAndHandles,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The floor, the sides, the back and the dividers.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let tray = RowTray::new(
        values.count("compartments"),
        values.get("each"),
        values.get("depth"),
        values.get("height"),
        values.get("front_height"),
    );
    tray.open_front().pieces(common)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn common() -> Common {
        Common::new(18.0, 6.0, 0.2)
    }

    /// The pieces for these values at their start but for `changes`.
    fn made(changes: &[(&str, f64)]) -> Vec<Piece> {
        let mut values = Values::starting(SETTINGS);
        for (key, v) in changes {
            values.set(SETTINGS.iter().find(|s| s.key() == *key).unwrap(), *v);
        }
        MAKER.pieces(&values, &common()).unwrap()
    }

    #[test]
    fn it_has_no_front_wall() {
        let names: Vec<_> = made(&[]).iter().map(Piece::name).collect();
        assert_eq!(names, ["Floor", "Back", "Side", "Divider"]);
    }

    #[test]
    fn each_divider_stands_in_a_slot_of_the_floor_and_one_of_the_back() {
        let pieces = made(&[]);
        let find = |name: &str| pieces.iter().find(|p| p.name() == name).unwrap();
        assert_eq!(find("Divider").count(), 2);
        assert_eq!(find("Floor").cuts().len(), 2);
        assert_eq!(find("Back").cuts().len(), 2);
    }

    #[test]
    fn a_compartment_takes_the_width_asked() {
        let pieces = made(&[("each", 70.0), ("compartments", 2.0)]);
        let floor = pieces.iter().find(|p| p.name() == "Floor").unwrap();
        assert_eq!(floor.size()[0], 2.0 * 70.0 + 3.0 * 18.0);
    }
}
