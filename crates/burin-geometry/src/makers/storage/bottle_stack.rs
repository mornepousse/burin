//! A stand that holds bottles lying down, one row on top of the next in a fridge or on a shelf: two cradles
//! scooped for each bottle, and beams between them. Where a beam meets a cradle, each is notched halfway, one
//! from the top and the other from the bottom, so they lock.

use super::tabbed::{Side, Tabbed};
use super::trimmed::without_circle;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// How much wider than a bottle its scoop is, in mm.
const BOTTLE_ROOM: f64 = 1.0;
/// How tall the beams are, in boards.
const BEAM_BOARDS: f64 = 2.0;

/// The stand's settings; lengths in mm. The scoop depth is how far a bottle sinks into a cradle.
const SETTINGS: &[Setting] = &[
    Setting::length("bottle", "Bottle diameter", 80.0, 40.0, 200.0),
    Setting::count("bottles", "Bottles in a row", 3, 1, 8),
    Setting::length("depth", "Depth", 80.0, 75.0, 400.0),
    Setting::length("sink", "Scoop depth", 20.0, 5.0, 100.0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "bottle_stack",
    family: Family::Storage,
    name: "Bottle Stand",
    about: "A stand for bottles lying in a row: two cradles scooped for the bottles, joined by beams that lock into them.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The two cradles and the beams between them.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let t = common.thickness();
    let (bottle, bottles, sink) = (values.get("bottle"), values.count("bottles"), values.get("sink"));
    let radius = (bottle + BOTTLE_ROOM) / 2.0;
    let beam = BEAM_BOARDS * t;
    let depth = values.get("depth");
    if sink >= radius {
        return Err(MakerProblem::NoRoom { what: "The scoops are deeper than the bottles are wide" });
    }
    if depth < 4.0 * t {
        return Err(MakerProblem::NoRoom { what: "Too short for two cradles of this board" });
    }
    if beam / 2.0 + common.cutter() > beam {
        return Err(MakerProblem::NoRoom { what: "The beams are too thin for the cutter" });
    }
    let slot = t + common.play();
    let cradle_height = beam + sink;
    let beams: Vec<f64> = (0..=bottles).map(|i| t + i as f64 * bottle).collect();
    let cradle = beams.iter().fold(Tabbed::new(bottles as f64 * bottle + 2.0 * t, cradle_height), |cradle, x| {
        cradle.notch(Side::Bottom, x - slot / 2.0, x + slot / 2.0, beam / 2.0)
    });
    let scooped = (0..bottles).fold(cradle.outline(common.relief()), |outline, i| {
        let centre = [t + (i as f64 + 0.5) * bottle, cradle_height + radius - sink];
        without_circle(&outline, centre, radius)
    });
    let beam_piece = [t, depth - t]
        .iter()
        .fold(Tabbed::new(depth, beam), |beam_piece, y| beam_piece.notch(Side::Top, y - slot / 2.0, y + slot / 2.0, beam / 2.0));
    Ok(vec![Piece::new("Cradle", scooped).copies(2), Piece::new("Beam", beam_piece.outline(common.relief())).copies(bottles + 1)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::signed_area;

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
    fn two_cradles_and_a_beam_between_each_two_bottles_and_at_the_ends() {
        let pieces = made(&[("bottles", 4.0)]).unwrap();
        assert_eq!(named(&pieces, "Cradle").count(), 2);
        assert_eq!(named(&pieces, "Beam").count(), 5);
    }

    #[test]
    fn a_cradle_is_as_wide_as_its_bottles_and_a_board_at_each_end() {
        let pieces = made(&[("bottle", 70.0), ("bottles", 3.0)]).unwrap();
        assert_eq!(named(&pieces, "Cradle").size()[0], 3.0 * 70.0 + 36.0);
    }

    #[test]
    fn the_cradle_is_scooped_to_the_depth_asked_for_each_bottle() {
        let pieces = made(&[("bottles", 2.0), ("sink", 25.0)]).unwrap();
        let cradle = named(&pieces, "Cradle");
        let height = cradle.size()[1];
        assert!((height - (36.0 + 25.0)).abs() < 1e-6);
        // The lowest point of the top edge, at the middle of a scoop, is `sink` under the highest.
        let scoop_bottoms = cradle.outline().iter().filter(|p| (p[1] - 36.0).abs() < 1e-6 && p[0] > 30.0 && p[0] < 180.0).count();
        assert_eq!(scoop_bottoms, 2, "one low point for each bottle");
    }

    #[test]
    fn the_cradle_and_the_beams_are_notched_halfway_from_opposite_sides() {
        let pieces = made(&[]).unwrap();
        let (cradle, beam) = (named(&pieces, "Cradle"), named(&pieces, "Beam"));
        assert_eq!(beam.size()[1], 36.0);
        assert!(cradle.outline().iter().any(|p| (p[1] - 18.0).abs() < 1.0 && p[0] > 20.0 && p[0] < 100.0));
        assert!(beam.outline().iter().any(|p| (p[1] - 18.0).abs() < 1.0 && p[0] > 10.0 && p[0] < 70.0));
        assert!(signed_area(cradle.outline()) > 0.0);
    }

    #[test]
    fn each_refusal_says_what_is_wrong() {
        let what = |changes: &[(&str, f64)]| match made(changes) {
            Err(MakerProblem::NoRoom { what }) => what,
            other => panic!("{other:?}"),
        };
        assert_eq!(what(&[("bottle", 30.0), ("sink", 40.0)]), "The scoops are deeper than the bottles are wide");
        let mut values = Values::starting(SETTINGS);
        values.set(SETTINGS.iter().find(|s| s.key() == "depth").unwrap(), 75.0);
        // Four boards of 20 mm are more than 75.
        let refused = MAKER.pieces(&values, &Common::new(20.0, 6.0, 0.2));
        assert!(matches!(refused, Err(MakerProblem::NoRoom { what: "Too short for two cradles of this board" })), "{refused:?}");
    }

    #[test]
    fn a_scoop_deeper_than_the_bottle_is_wide_is_refused() {
        let refused = made(&[("bottle", 30.0), ("sink", 40.0)]);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }
}
