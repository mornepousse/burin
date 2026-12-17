//! A tray of one row of compartments, high at the back and low at the front: for cards, tokens or small
//! parts to pick from. The top of its sides is a slope, and the dividers follow it.

use super::row_tray::RowTray;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// The tray's settings; lengths in mm. The width of a compartment is inside, between its walls.
const SETTINGS: &[Setting] = &[
    Setting::count("compartments", "Compartments", 3, 1, 12),
    Setting::length("each", "Width of a compartment", 50.0, 10.0, 400.0),
    Setting::length("depth", "Depth", 120.0, 70.0, 1000.0),
    Setting::length("height", "Back height", 120.0, 70.0, 600.0),
    Setting::length("front_height", "Front height", 80.0, 70.0, 600.0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "slanted_tray",
    family: Family::Storage,
    name: "Slanted Tray",
    about: "A row of compartments with a high back and a low front, to pick cards, tokens or small parts from.",
    settings: SETTINGS,
    joints: Joints::FingersAndHandles,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The floor, the walls and the dividers.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let tray = RowTray::new(
        values.count("compartments"),
        values.get("each"),
        values.get("depth"),
        values.get("height"),
        values.get("front_height"),
    );
    tray.pieces(common)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::makers::tests::fingers::{fingers_at, interlock};

    /// The play the tests leave in the joints, in mm.
    const PLAY: f64 = 0.2;

    fn common() -> Common {
        Common::new(18.0, 6.0, PLAY)
    }

    /// The pieces for these values at their start but for `changes`.
    fn made(changes: &[(&str, f64)]) -> Vec<Piece> {
        let mut values = Values::starting(SETTINGS);
        for (key, v) in changes {
            values.set(SETTINGS.iter().find(|s| s.key() == *key).unwrap(), *v);
        }
        MAKER.pieces(&values, &common()).unwrap()
    }

    fn named<'a>(pieces: &'a [Piece], name: &str) -> &'a Piece {
        pieces.iter().find(|p| p.name() == name).unwrap()
    }

    /// The highest the outline reaches between `from` and `to` along it.
    fn top_between(piece: &Piece, from: f64, to: f64) -> f64 {
        piece.outline().iter().filter(|p| p[0] >= from && p[0] <= to).map(|p| p[1]).fold(f64::MIN, f64::max)
    }

    #[test]
    fn three_compartments_have_two_dividers() {
        let pieces = made(&[]);
        assert_eq!(named(&pieces, "Divider").count(), 2);
        assert_eq!(named(&pieces, "Front").size(), [3.0 * 50.0 + 4.0 * 18.0, 80.0]);
        assert_eq!(named(&pieces, "Back").size()[1], 120.0);
    }

    #[test]
    fn the_sides_slope_from_the_front_wall_up_to_the_back_wall() {
        let side = made(&[]).into_iter().find(|p| p.name() == "Side").unwrap();
        assert!((side.size()[1] - 120.0).abs() < 0.1 && side.size()[0] == 120.0);
        assert_eq!(top_between(&side, 0.0, 18.0), 80.0);
        assert!((top_between(&side, 101.0, 120.0) - 120.0).abs() < 0.1);
        let line = |x: f64| 80.0 + (x - 18.0) * 40.0 / 84.0;
        assert!(side.outline().iter().all(|p| p[1] <= line(p[0].clamp(18.0, 102.0)) + 1e-3), "nothing above the slope");
        assert!(side.outline().iter().any(|p| p[1] > 79.9 && (p[1] - line(p[0].clamp(18.0, 102.0))).abs() < 1e-3), "and the slope is cut");
    }

    #[test]
    fn the_dividers_follow_the_slope_a_floor_lower() {
        let pieces = made(&[]);
        let divider = named(&pieces, "Divider");
        assert!((top_between(divider, 18.0, 19.0) - (80.0 - 18.0)).abs() < 1.0);
        assert!((top_between(divider, 100.0, 102.0) - (120.0 - 18.0)).abs() < 1.0);
    }

    #[test]
    fn the_front_wall_meets_the_sides_with_fingers_facing() {
        let pieces = made(&[("each", 120.0), ("compartments", 2.0), ("depth", 200.0), ("height", 400.0), ("front_height", 260.0)]);
        let (front, side) = (named(&pieces, "Front"), named(&pieces, "Side"));
        interlock(&fingers_at(side.outline(), 0, 0.0), &fingers_at(front.outline(), 0, 0.0), [0.0, 260.0], PLAY);
    }

    #[test]
    fn a_front_as_high_as_the_back_gives_level_sides() {
        let side = made(&[("front_height", 120.0)]).into_iter().find(|p| p.name() == "Side").unwrap();
        assert_eq!(top_between(&side, 0.0, 120.0), 120.0);
        assert_eq!(side.outline().iter().filter(|p| p[1] == 120.0).count(), 2);
    }
}
