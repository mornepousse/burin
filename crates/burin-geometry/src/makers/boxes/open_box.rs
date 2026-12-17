//! A box with no top and no front: a base, a back and two sides, jointed with fingers.
//!
//! The model to copy for a jointed one. Its sizes give the length of every joint; one [`Edge`] per
//! direction is cut into the fingers chosen, and each piece takes it from its own side: the one that
//! keeps its ends ([`EdgeSide::Keeps`]) or the one that gives them ([`EdgeSide::Gives`]). An open side
//! is a plain edge. [`jointed`] traces each piece from its four edges, and the checks refuse a board
//! too thick for the sizes and gaps the cutter can't go into.

use crate::boxes::edge::{Edge, EdgeSide};
use crate::makers::handles::handled;
use crate::makers::joints::{board_fits, fingered, gaps_fit, jointed};
use crate::makers::stackable::walled;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// Whether the sizes are those of the inside or of the outside, in the order of the choice.
const MEASURES: &[&str] = &["Inside", "Outside"];
/// The place of the outside in [`MEASURES`].
const OUTSIDE: usize = 1;

/// The box's settings; lengths in mm. The finger counts start as the box maker's do for this box on
/// a board of 18: fingers about three boards wide. An even count is taken as the next odd one, and a count whose fingers
/// would be too narrow to cut is brought down to the most that fit.
const SETTINGS: &[Setting] = &[
    Setting::length("width", "Width", 200.0, 70.0, 2000.0),
    Setting::length("depth", "Depth", 150.0, 70.0, 2000.0),
    Setting::length("height", "Height", 100.0, 70.0, 2000.0),
    Setting::choice("measured", "Measured", MEASURES, OUTSIDE),
    Setting::count("fingers_width", "Fingers along the width", 3, 3, 51),
    Setting::count("fingers_depth", "Fingers along the depth", 3, 3, 51),
    Setting::count("fingers_height", "Fingers up the height", 3, 3, 51),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "open_box",
    family: Family::Boxes,
    name: "Open-Front Box",
    about: "A box with no top and no front, jointed with fingers: a tray to slide things into, or a shelf.",
    settings: SETTINGS,
    joints: Joints::FingersAndHandles,
    stackable: true,
    assembly: Assembly::glued(),
    build,
};

/// The base, the back and the two sides. The back keeps the ends of its edges: it holds the two
/// corners where three pieces meet. The base keeps the ends of its edges along the sides.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let [w, d, h] = outside(values, common);
    board_fits(&[w, d, h], common)?;
    let t = common.thickness();
    let counted = |length: f64, key: &str| fingered(length, common, values.count(key));
    let (x, y, z) = (counted(w, "fingers_width")?, counted(d, "fingers_depth")?, counted(h, "fingers_height")?);
    gaps_fit(&[x, y, z], common)?;
    let open = |e: Edge| Edge::plain(e.length(), t);
    let (keeps, gives) = (EdgeSide::Keeps, EdgeSide::Gives);
    // Each piece's edges: bottom, right, top, left. The base's bottom is the open front; a side's
    // left edge is the open front, its right one meets the back.
    let base = [open(x), y.side(keeps), x.side(gives), y.side(keeps)];
    let back = [x.side(keeps), z.side(keeps), open(x), z.side(keeps)];
    let side = [y.side(gives), z.side(gives), open(y), open(z)];
    // The right side is the left one turned over: its fingers, an odd count, are alike from both ends. The sides take the handles.
    let side_piece = handled(walled("Side", &side, common)?, common)?;
    Ok(vec![jointed("Base", &base, common), walled("Back", &back, common)?, side_piece.copies(2)])
}

/// The outside width, depth and height: those asked, or with the boards round the inside added, a
/// side on each hand, the back behind and the base under.
fn outside(values: &Values, common: &Common) -> [f64; 3] {
    let asked = [values.get("width"), values.get("depth"), values.get("height")];
    if values.count("measured") == OUTSIDE {
        return asked;
    }
    let t = common.thickness();
    [asked[0] + 2.0 * t, asked[1] + t, asked[2] + t]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boxes::BoxSpec;
    use crate::makers::find;
    use crate::makers::tests::fingers::{fingers_at, interlock};

    /// The play the tests leave in the joints, in mm.
    const PLAY: f64 = 0.2;

    fn common() -> Common {
        Common::new(18.0, 6.0, PLAY)
    }

    /// The values at their start but for these.
    fn values(changes: &[(&str, f64)]) -> Values {
        let mut values = Values::starting(SETTINGS);
        for (key, v) in changes {
            let setting = SETTINGS.iter().find(|s| s.key() == *key).unwrap();
            values.set(setting, *v);
        }
        values
    }

    /// The pieces for these values, by name.
    fn made(changes: &[(&str, f64)]) -> [Piece; 3] {
        let pieces = MAKER.pieces(&values(changes), &common()).unwrap();
        let named = |name: &str| pieces.iter().find(|p| p.name() == name).unwrap().clone();
        [named("Base"), named("Back"), named("Side")]
    }

    #[test]
    fn it_is_in_the_catalogue() {
        assert!(find("open_box").is_some_and(|m| m.family == Family::Boxes));
    }

    #[test]
    fn it_has_four_pieces() {
        let pieces = MAKER.pieces(&values(&[]), &common()).unwrap();
        assert_eq!(pieces.iter().map(Piece::count).sum::<usize>(), 4);
        assert_eq!(pieces.iter().map(Piece::name).collect::<Vec<_>>(), ["Base", "Back", "Side"]);
    }

    #[test]
    fn measured_outside_the_box_is_the_size_asked() {
        let [base, back, side] = made(&[]);
        assert_eq!(base.size(), [200.0, 150.0]);
        assert_eq!(back.size(), [200.0, 100.0]);
        assert_eq!(side.size(), [150.0, 100.0]);
    }

    #[test]
    fn measured_inside_the_boards_go_round_it() {
        let [base, back, side] = made(&[("measured", 0.0)]);
        assert_eq!(base.size(), [236.0, 168.0]);
        assert_eq!(back.size(), [236.0, 118.0]);
        assert_eq!(side.size(), [168.0, 118.0]);
    }

    #[test]
    fn the_back_and_the_base_have_one_edge_with_fingers_facing() {
        let [base, back, _] = made(&[("fingers_width", 7.0)]);
        assert_eq!(base.size()[0], back.size()[0]);
        // The back's bottom edge, and the base's back edge.
        let (from_back, from_base) = (fingers_at(back.outline(), 1, 0.0), fingers_at(base.outline(), 1, 150.0));
        interlock(&from_back, &from_base, [0.0, 200.0], PLAY);
        assert_eq!(from_back.len() + from_base.len(), 7, "the corners go with the back's end fingers");
    }

    #[test]
    fn the_sides_meet_the_base_and_the_back_fingers_facing() {
        let [base, back, side] = made(&[("fingers_depth", 5.0), ("fingers_height", 5.0)]);
        // A side's bottom edge and the base's side edge, from the open front to the back's face.
        interlock(&fingers_at(side.outline(), 1, 0.0), &fingers_at(base.outline(), 0, 0.0), [0.0, 150.0 - 18.0], PLAY);
        // A side's back edge and the back's side edge, from the bottom up.
        interlock(&fingers_at(side.outline(), 0, 150.0), &fingers_at(back.outline(), 0, 0.0), [0.0, 100.0], PLAY);
    }

    #[test]
    fn a_cutter_of_6_cuts_it_from_a_board_of_18() {
        let pieces = MAKER.pieces(&values(&[]), &common());
        assert!(pieces.is_ok_and(|p| crate::makers::machinable(&p, &common()).is_ok()));
    }

    #[test]
    fn the_finger_counts_start_as_the_box_maker_s() {
        let sizes = [("fingers_width", 200.0), ("fingers_depth", 150.0), ("fingers_height", 100.0)];
        for (key, size) in sizes {
            let start = Values::starting(SETTINGS).count(key);
            assert_eq!(start, BoxSpec::fingers_near(size, 18.0, 3.0 * 18.0), "{key}");
        }
    }

    #[test]
    fn an_even_finger_count_is_the_next_odd_one() {
        let (four, five) = (made(&[("fingers_width", 4.0)]), made(&[("fingers_width", 5.0)]));
        assert_eq!(four, five);
        let [base, back, _] = four;
        assert_eq!(fingers_at(back.outline(), 1, 0.0).len() + fingers_at(base.outline(), 1, 150.0).len(), 5);
    }

    #[test]
    fn too_many_fingers_are_cut_down_to_those_the_cutter_can_cut() {
        // 164 mm between the corners: 15 fingers of 10.9 mm are the most that clear two reliefs of a 6 mm cutter.
        let [base_many, back_many, _] = made(&[("fingers_width", 51.0)]);
        let [base_most, back_most, _] = made(&[("fingers_width", 15.0)]);
        assert_eq!((base_many, back_many), (base_most, back_most));
    }

    #[test]
    fn a_wall_too_short_for_fingers_the_cutter_can_cut_is_refused() {
        // 34 mm between the boards: a 12 mm cutter's reliefs leave room for no three fingers.
        let refused = MAKER.pieces(&values(&[("height", 70.0)]), &Common::new(18.0, 12.0, PLAY));
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }

    #[test]
    fn a_board_too_thick_for_the_box_is_refused() {
        let refused = MAKER.pieces(&values(&[("height", 40.0)]), &Common::new(20.0, 6.0, PLAY));
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }
}
