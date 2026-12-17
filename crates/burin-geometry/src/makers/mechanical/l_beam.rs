//! An L beam: two boards jointed with fingers along their length, at a right angle, as the angle between a shelf and
//! its upright, or the edge of a frame. Their sizes are the outside ones.

use crate::boxes::edge::{Edge, EdgeSide};
use crate::makers::joints::{board_fits, fingered, gaps_fit, jointed};
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// The beam's settings; lengths in mm.
const SETTINGS: &[Setting] = &[
    Setting::length("first", "First leg (outside)", 80.0, 40.0, 1000.0),
    Setting::length("second", "Second leg (outside)", 80.0, 40.0, 1000.0),
    Setting::length("length", "Length of the beam", 300.0, 80.0, 2000.0),
    Setting::count("fingers", "Fingers along the beam", 5, 3, 51),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "l_beam",
    family: Family::Mechanical,
    name: "L Beam",
    about: "Two boards jointed with fingers at a right angle: an angle bracket, as long as you want.",
    settings: SETTINGS,
    joints: Joints::Fingers,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The two legs. The first keeps the ends of the fingers along the corner, the second gives them.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let (first, second, length) = (values.get("first"), values.get("second"), values.get("length"));
    board_fits(&[length, first, second], common)?;
    let t = common.thickness();
    let corner = fingered(length, common, values.count("fingers"))?;
    gaps_fit(&[corner], common)?;
    let open = |along: f64| Edge::plain(along, t);
    // Each leg's edges: bottom, right, top, left; the corner is the first leg's right edge and the second's left one.
    let first_leg = [open(first), corner.side(EdgeSide::Keeps), open(first), open(length)];
    let second_leg = [open(second), open(length), open(second), corner.side(EdgeSide::Gives)];
    Ok(vec![jointed("First Leg", &first_leg, common), jointed("Second Leg", &second_leg, common)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::makers::find;
    use crate::makers::tests::fingers::{fingers_at, interlock};

    /// The play the tests leave in the joints, in mm.
    const PLAY: f64 = 0.2;

    fn common() -> Common {
        Common::new(18.0, 6.0, PLAY)
    }

    /// The pieces at the start but for these.
    fn made(changes: &[(&str, f64)]) -> Result<Vec<Piece>, MakerProblem> {
        let mut values = Values::starting(SETTINGS);
        for (key, v) in changes {
            values.set(SETTINGS.iter().find(|s| s.key() == *key).unwrap(), *v);
        }
        MAKER.pieces(&values, &common())
    }

    #[test]
    fn it_is_in_the_catalogue() {
        assert!(find("l_beam").is_some_and(|m| m.family == Family::Mechanical && m.joints == Joints::Fingers));
    }

    #[test]
    fn it_has_two_legs_of_the_sizes_asked_as_long_as_the_beam() {
        let pieces = made(&[("first", 100.0), ("second", 60.0), ("length", 250.0)]).unwrap();
        assert_eq!(pieces.iter().map(Piece::name).collect::<Vec<_>>(), ["First Leg", "Second Leg"]);
        assert_eq!(pieces[0].size(), [100.0, 250.0]);
        assert_eq!(pieces[1].size(), [60.0, 250.0]);
    }

    #[test]
    fn the_corner_is_two_edges_of_fingers_facing() {
        let pieces = made(&[("fingers", 7.0)]).unwrap();
        let (from_first, from_second) = (fingers_at(pieces[0].outline(), 0, 80.0), fingers_at(pieces[1].outline(), 0, 0.0));
        interlock(&from_first, &from_second, [0.0, 300.0], PLAY);
        assert_eq!(from_first.len() + from_second.len(), 7);
    }

    #[test]
    fn fewer_fingers_are_cut_when_too_many_would_be_too_narrow_and_a_beam_too_short_for_the_board_is_refused() {
        let refused = made(&[("length", 80.0), ("fingers", 9.0)]);
        assert!(refused.is_ok(), "fewer fingers are used when they are too many: {refused:?}");
        let mut values = Values::starting(SETTINGS);
        values.set(SETTINGS.iter().find(|s| s.key() == "length").unwrap(), 80.0);
        let on_a_thick_board = MAKER.pieces(&values, &Common::new(50.0, 6.0, PLAY));
        assert!(matches!(on_a_thick_board, Err(MakerProblem::NoRoom { .. })), "{on_a_thick_board:?}");
    }
}
