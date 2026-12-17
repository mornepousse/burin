//! A Z or U beam: three boards jointed with fingers along their length, the web in the middle with a leg at each end.
//! With the legs on opposite sides of the web it is a Z, on the same side a U. Their sizes are the outside ones.

use crate::boxes::edge::{Edge, EdgeSide};
use crate::makers::joints::{board_fits, fingered, gaps_fit, jointed};
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// The beam's settings; lengths in mm.
const SETTINGS: &[Setting] = &[
    Setting::length("first", "First leg (outside)", 60.0, 40.0, 1000.0),
    Setting::length("web", "Web (outside)", 100.0, 50.0, 1000.0),
    Setting::length("second", "Second leg (outside)", 60.0, 40.0, 1000.0),
    Setting::length("length", "Length of the beam", 300.0, 80.0, 2000.0),
    Setting::count("fingers", "Fingers along the beam", 5, 3, 51),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "z_beam",
    family: Family::Mechanical,
    name: "Z or U Beam",
    about:
        "Three boards jointed with fingers at right angles: put the legs on opposite sides of the web for a Z, on the same side for a U.",
    settings: SETTINGS,
    joints: Joints::Fingers,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The web, which keeps the ends of the fingers along both its edges, and a leg at each, which give them.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let (first, web, second) = (values.get("first"), values.get("web"), values.get("second"));
    let length = values.get("length");
    // Each board is longer than twice the board's thickness across, so the fingers of its two edges don't meet.
    board_fits(&[length, first, web, second], common)?;
    let t = common.thickness();
    let corner = fingered(length, common, values.count("fingers"))?;
    gaps_fit(&[corner], common)?;
    let open = |along: f64| Edge::plain(along, t);
    // Each board's edges: bottom, right, top, left. The first leg's right edge meets the web's left one, and the
    // web's right edge meets the second leg's left one.
    let first_leg = [open(first), corner.side(EdgeSide::Gives), open(first), open(length)];
    let middle = [open(web), corner.side(EdgeSide::Keeps), open(web), corner.side(EdgeSide::Keeps)];
    let second_leg = [open(second), open(length), open(second), corner.side(EdgeSide::Gives)];
    Ok(vec![jointed("First Leg", &first_leg, common), jointed("Web", &middle, common), jointed("Second Leg", &second_leg, common)])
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
        assert!(find("z_beam").is_some_and(|m| m.family == Family::Mechanical && m.joints == Joints::Fingers));
    }

    #[test]
    fn it_has_a_web_between_two_legs_as_long_as_the_beam() {
        let pieces = made(&[("first", 50.0), ("web", 120.0), ("second", 70.0), ("length", 200.0)]).unwrap();
        assert_eq!(pieces.iter().map(Piece::name).collect::<Vec<_>>(), ["First Leg", "Web", "Second Leg"]);
        assert_eq!(pieces.iter().map(Piece::size).collect::<Vec<_>>(), [[50.0, 200.0], [120.0, 200.0], [70.0, 200.0]]);
    }

    #[test]
    fn each_leg_meets_the_web_with_fingers_facing() {
        let pieces = made(&[("fingers", 7.0)]).unwrap();
        let (first, web, second) = (&pieces[0], &pieces[1], &pieces[2]);
        interlock(&fingers_at(first.outline(), 0, 60.0), &fingers_at(web.outline(), 0, 0.0), [0.0, 300.0], PLAY);
        interlock(&fingers_at(second.outline(), 0, 0.0), &fingers_at(web.outline(), 0, 100.0), [0.0, 300.0], PLAY);
    }
}
