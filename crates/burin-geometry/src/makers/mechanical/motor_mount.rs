//! A bracket for a stepper motor: a plate the motor's face is screwed to, a back plate to fix the bracket by through
//! two slots, and a gusset on each side, all jointed with fingers at right angles. The motor goes between the gussets,
//! its boss through the round opening of the plate.

use super::motor_frame::{Frame, BRACKET_FRAME_NAMES};
use super::stadium::upright_slot;
use crate::boxes::edge::{Edge, EdgeSide};
use crate::geom::circle;
use crate::makers::joints::{board_fits, fingered, gaps_fit, jointed, jointed_trimmed};
use crate::makers::storage::holes::with_hole;
use crate::makers::storage::trimmed::below;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// How far a fixing slot is from the side of the back plate's flat part, and from its ends, in mm.
const SLOT_EDGE_ROOM: f64 = 3.0;
const SLOT_END_ROOM: f64 = 4.0;
/// How much wood is left between the two slots, in mm.
const BETWEEN_SLOTS: f64 = 2.0;

/// The bracket's settings; lengths in mm. The motor's size gives the plate's, and the holes in it.
const SETTINGS: &[Setting] = &[
    Setting::choice("motor", "Motor size", BRACKET_FRAME_NAMES, 0),
    Setting::length("height", "Height of the back plate", 100.0, 80.0, 600.0),
    Setting::length("slot_length", "Length of the fixing slots", 30.0, 15.0, 300.0),
    Setting::length("slot_width", "Width of the fixing slots", 8.0, 7.0, 30.0),
    Setting::count("fingers_width", "Fingers along the width", 3, 3, 51),
    Setting::count("fingers_depth", "Fingers along the depth", 3, 3, 51),
    Setting::count("fingers_height", "Fingers up the height", 3, 3, 51),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "motor_mount",
    family: Family::Mechanical,
    name: "Stepper Motor Mount",
    about:
        "A bracket for a stepper motor, jointed with fingers: a plate for the motor, a back plate with slots to fix it by, and two gussets.",
    settings: SETTINGS,
    joints: Joints::Fingers,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The plate, the back plate and the two gussets. The back plate keeps the ends of its fingers, like the back of an
/// open box; the plate keeps its sides, and the gussets give theirs.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let frame = Frame::for_bracket(values.count("motor"));
    let t = common.thickness();
    // The motor goes between the gussets, with the joint's play on each side of its square face, and against the
    // back plate, with a board's room in front of it.
    let (width, depth, height) = (frame.face() + 2.0 * t + 2.0 * common.play(), frame.face() + 2.0 * t, values.get("height"));
    board_fits(&[width, depth, height], common)?;
    let counted = |length: f64, key: &str| fingered(length, common, values.count(key));
    let (x, y, z) = (counted(width, "fingers_width")?, counted(depth, "fingers_depth")?, counted(height, "fingers_height")?);
    gaps_fit(&[x, y, z], common)?;
    let open = |e: Edge| Edge::plain(e.length(), t);
    let (keeps, gives) = (EdgeSide::Keeps, EdgeSide::Gives);
    let plate = [open(x), y.side(keeps), x.side(gives), y.side(keeps)];
    let back = [x.side(keeps), z.side(keeps), open(x), z.side(keeps)];
    let gusset = [y.side(gives), z.side(gives), open(y), open(z)];
    let plate = motor_holes(jointed("Motor Plate", &plate, common), frame, [width, depth], common);
    let back = fixing_slots(jointed("Back Plate", &back, common), frame, [width, height], values, common)?;
    let sloped = sloping_gusset(&gusset, [depth, height], common)?;
    Ok(vec![plate, back, sloped.copies(2)])
}

/// The plate with the round opening for the motor's boss in the middle and the four holes for its screws.
fn motor_holes(plate: Piece, frame: Frame, [width, depth]: [f64; 2], common: &Common) -> Piece {
    let middle = [width / 2.0, depth / 2.0];
    let half = frame.spacing() / 2.0;
    let mut plate = plate.with_cut(circle(middle, frame.opening() / 2.0));
    for corner in [[-half, -half], [half, -half], [half, half], [-half, half]] {
        plate = with_hole(plate, [middle[0] + corner[0], middle[1] + corner[1]], frame.screw_hole(), common);
    }
    plate
}

/// The back plate with its two slots, side by side, to fix the bracket by; refused when they don't fit the plate.
fn fixing_slots(back: Piece, frame: Frame, [width, height]: [f64; 2], values: &Values, common: &Common) -> Result<Piece, MakerProblem> {
    let (length, across) = (values.get("slot_length"), values.get("slot_width"));
    let apart = frame.face() / 2.0 - across / 2.0 - SLOT_EDGE_ROOM;
    if apart * 2.0 < across + BETWEEN_SLOTS {
        return Err(MakerProblem::NoRoom { what: "The fixing slots don't fit side by side" });
    }
    if length < across {
        return Err(MakerProblem::NoRoom { what: "A fixing slot can't be shorter than it is wide" });
    }
    if length / 2.0 + common.thickness() + SLOT_END_ROOM > height / 2.0 {
        return Err(MakerProblem::NoRoom { what: "The fixing slots are too long for the back plate" });
    }
    let middle = [width / 2.0, height / 2.0];
    let slots = [-apart, apart].map(|side| upright_slot([middle[0] + side, middle[1]], length, across));
    Ok(slots.into_iter().fold(back, |back, slot| back.with_cut(slot)))
}

/// A gusset: a board whose top slopes from a short front up to the full height of the back plate.
fn sloping_gusset(edges: &[Edge; 4], [depth, height]: [f64; 2], common: &Common) -> Result<Piece, MakerProblem> {
    let front = common.thickness() + common.cutter();
    let top_starts = depth - common.thickness() - common.cutter();
    if top_starts <= 0.0 || height < front + common.cutter() {
        return Err(MakerProblem::NoRoom { what: "The back plate is too low for the gussets" });
    }
    let slope = [[0.0, front], [top_starts, height]];
    Ok(jointed_trimmed("Gusset", edges, common, |outline| below(outline, &slope)))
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

    fn named<'a>(pieces: &'a [Piece], name: &str) -> &'a Piece {
        pieces.iter().find(|p| p.name() == name).unwrap()
    }

    #[test]
    fn it_is_in_the_catalogue() {
        assert!(find("motor_mount").is_some_and(|m| m.family == Family::Mechanical && m.joints == Joints::Fingers));
    }

    #[test]
    fn it_has_a_plate_a_back_plate_and_two_gussets() {
        let pieces = made(&[]).unwrap();
        assert_eq!(pieces.iter().map(Piece::count).sum::<usize>(), 4);
        assert_eq!(named(&pieces, "Gusset").count(), 2);
    }

    #[test]
    fn the_plate_is_the_motor_s_face_with_a_board_on_each_side_and_has_its_four_screws_and_boss() {
        let pieces = made(&[]).unwrap();
        let plate = named(&pieces, "Motor Plate");
        assert_eq!(plate.size(), [42.3 + 36.0 + 2.0 * PLAY, 42.3 + 36.0]);
        // The boss opening is cut, the four screw holes of 3.4 are drilled.
        assert_eq!(plate.cuts().len(), 1);
        assert_eq!(plate.drills().len(), 4);
        let middle = [(42.3 + 36.0 + 2.0 * PLAY) / 2.0, (42.3 + 36.0) / 2.0];
        assert!(plate.drills().iter().all(|([x, y], dia)| (*dia - 3.4).abs() < 1e-9
            && ((x - middle[0]).abs() - 15.5).abs() < 1e-9
            && ((y - middle[1]).abs() - 15.5).abs() < 1e-9));
    }

    #[test]
    fn a_bigger_motor_gives_a_bigger_plate() {
        let pieces = made(&[("motor", 1.0)]).unwrap();
        assert_eq!(named(&pieces, "Motor Plate").size(), [56.4 + 36.0 + 2.0 * PLAY, 56.4 + 36.0]);
    }

    #[test]
    fn the_gussets_leave_the_joint_s_play_on_each_side_of_the_motors_square() {
        for (motor, face) in [(0.0, 42.3), (1.0, 56.4)] {
            let pieces = made(&[("motor", motor)]).unwrap();
            let between_gussets = named(&pieces, "Motor Plate").size()[0] - 2.0 * 18.0;
            assert!((between_gussets - (face + 2.0 * PLAY)).abs() < 1e-9, "{between_gussets}");
        }
    }

    #[test]
    fn the_back_plate_has_two_slots_side_by_side() {
        let pieces = made(&[]).unwrap();
        let back = named(&pieces, "Back Plate");
        assert_eq!(back.cuts().len(), 2);
        let middle = |cut: &Vec<[f64; 2]>| cut.iter().map(|p| p[0]).sum::<f64>() / cut.len() as f64;
        let (first, second) = (middle(&back.cuts()[0]), middle(&back.cuts()[1]));
        assert!(((first + second) / 2.0 - back.size()[0] / 2.0).abs() < 1e-6, "{first} {second}");
    }

    #[test]
    fn the_plate_the_back_and_the_gussets_meet_with_fingers_facing() {
        let pieces = made(&[("height", 200.0), ("fingers_height", 9.0)]).unwrap();
        let (plate, back, gusset) = (named(&pieces, "Motor Plate"), named(&pieces, "Back Plate"), named(&pieces, "Gusset"));
        let size = plate.size()[1];
        // Three fingers across the 78.3 between them: one of the plate's and two of the back's, apart.
        let (from_plate, from_back) = (fingers_at(plate.outline(), 1, size), fingers_at(back.outline(), 1, 0.0));
        assert_eq!((from_plate.len(), from_back.len()), (1, 2));
        assert!(from_back[0][1] < from_plate[0][0] && from_plate[0][1] < from_back[1][0]);
        let height = back.size()[1];
        interlock(&fingers_at(gusset.outline(), 0, size), &fingers_at(back.outline(), 0, 0.0), [0.0, height], PLAY);
    }

    #[test]
    fn the_plate_and_the_gusset_interlock_along_their_joint() {
        // A thin board and a fine cutter, so that the joint has fingers enough to follow each other.
        let board = 6.0;
        let mut values = Values::starting(SETTINGS);
        let depth_fingers = SETTINGS.iter().find(|s| s.key() == "fingers_depth").unwrap();
        values.set(depth_fingers, 9.0);
        let pieces = MAKER.pieces(&values, &Common::new(board, 2.0, PLAY)).unwrap();
        let (plate, gusset) = (named(&pieces, "Motor Plate"), named(&pieces, "Gusset"));
        let [width, depth] = plate.size();
        // The plate's side edge, which runs along its depth, against the foot of the gusset: their fingers come one
        // after the other. The joint ends a board short of the plate's depth, where the back plate stands.
        let from_plate = fingers_at(plate.outline(), 0, width);
        let from_gusset = fingers_at(gusset.outline(), 1, 0.0);
        assert!(from_plate.len() >= 2 && from_gusset.len() >= 2, "{from_plate:?} {from_gusset:?}");
        interlock(&from_plate, &from_gusset, [0.0, depth - board], PLAY);
    }

    #[test]
    fn the_gussets_slope_up_to_the_back_plate_and_leave_a_short_front() {
        let pieces = made(&[]).unwrap();
        let gusset = named(&pieces, "Gusset");
        let top_at =
            |from: f64, to: f64| gusset.outline().iter().filter(|p| p[0] >= from && p[0] <= to).map(|p| p[1]).fold(f64::MIN, f64::max);
        assert!((top_at(0.0, 1.0) - 24.0).abs() < 1.0, "{}", top_at(0.0, 1.0));
        // Past the first 24 mm of the front the top climbs, and from 54.3 on it is level at the back plate's height.
        assert!((top_at(54.0, 61.0) - 100.0).abs() < 1e-3);
    }

    #[test]
    fn slots_that_do_not_fit_the_back_plate_are_refused() {
        let refused = made(&[("slot_length", 80.0)]);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }
}
