//! A board with rows of slots to hang hooks from, the rows shifted half a step from one to the next,
//! and the hooks: each a small board with a lip at its end and a tab that goes through a slot of the board.

use super::back::{level, Back};
use super::hanging::{Hanging, HANG_HOLE, HANG_SINK, INSET};
use super::rib::Rib;
use super::room::cutter_fits;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// The least wood left between two slots, in mm.
const WEB: f64 = 6.0;
/// The width of a hook's lip, in mm.
const LIP_WIDTH: f64 = 14.0;
/// The width of a batten, in mm: it lies behind a hanging hole, which is in its middle.
const BATTEN_WIDTH: f64 = 30.0;
/// The board between the side of the pegboard and the nearest slot, in mm: room for the batten behind.
const SIDE: f64 = BATTEN_WIDTH + 10.0;
/// How deep a hook's foot is behind the board, as a share of the battens' thickness, which is the board's.
const FOOT_SHARE: f64 = 0.5;
/// How far a hook's foot hangs below its tab, as a share of the tab's height.
const DROP_SHARE: f64 = 0.5;

/// The board's settings; lengths in mm. The tab is the height of a hook's tab, so of a slot.
const SETTINGS: &[Setting] = &[
    Setting::count("columns", "Slots in a row", 4, 2, 10),
    Setting::count("rows", "Rows", 3, 1, 10),
    Setting::length("pitch_x", "Space between slots along a row", 45.0, 30.0, 120.0),
    Setting::length("pitch_y", "Space between rows", 55.0, 51.25, 150.0),
    Setting::length("tab", "Height of a hook's tab", 30.0, 12.0, 80.0),
    Setting::count("hooks", "Hooks", 3, 1, 20),
    Setting::length("reach", "Distance of a hook from the board", 55.0, 30.0, 150.0),
    Setting::length("lip", "Height of a hook's lip", 20.0, 8.0, 60.0),
    HANG_HOLE,
    HANG_SINK,
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "pegboard",
    family: Family::Wall,
    name: "Pegboard with Hooks",
    about: "A board for the wall, stood off it on two battens, with rows of slots and hooks that catch behind it, to hang tools.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The board, the two battens that stand it off the wall, and the hook.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let (t, play) = (common.thickness(), common.play());
    let (pitch_x, pitch_y, tab) = (values.get("pitch_x"), values.get("pitch_y"), values.get("tab"));
    let (reach, lip) = (values.get("reach"), values.get("lip"));
    let (columns, rows) = (values.count("columns"), values.count("rows"));
    cutter_fits("A notch", reach - LIP_WIDTH, common)?;
    let slot_width = t + play;
    let hook = Rib::new("Hook", body_of(reach, tab, lip)).with_foot(FOOT_SHARE * t, DROP_SHARE * tab);
    let slot_height = hook.slot_height(common);
    if pitch_x < slot_width + WEB || pitch_y < slot_height + WEB {
        return Err(MakerProblem::NoRoom { what: "The slots are too near each other" });
    }
    let shifted = rows > 1;
    let mut cuts = Vec::new();
    for row in 0..rows {
        let shift = if row % 2 == 1 { pitch_x / 2.0 } else { 0.0 };
        for column in 0..columns {
            let at = SIDE + slot_width / 2.0 + shift + column as f64 * pitch_x;
            cuts.push(hook.slot_in_back(at, level(row as f64 * pitch_y), common));
        }
    }
    let width = 2.0 * SIDE + slot_width + (columns - 1) as f64 * pitch_x + if shifted { pitch_x / 2.0 } else { 0.0 };
    let content = (rows - 1) as f64 * pitch_y + slot_height;
    let back = Back::new(width, content).named("Board").with_cuts(cuts);
    let height = back.height();
    let hanging = Hanging::of(values);
    let board = back.piece(&hanging, common)?;
    let batten = Piece::new("Batten", vec![[0.0, 0.0], [BATTEN_WIDTH, 0.0], [BATTEN_WIDTH, height], [0.0, height]]);
    let batten = hanging.through(batten, [BATTEN_WIDTH / 2.0, height - INSET], common);
    Ok(vec![board, batten.copies(2), hook.piece(common).copies(values.count("hooks"))])
}

/// The hook seen from the side: an arm with a lip at its end, the tab `tab` tall being the edge against the board.
fn body_of(reach: f64, tab: f64, lip: f64) -> Vec<[f64; 2]> {
    vec![[0.0, 0.0], [reach, 0.0], [reach, tab + lip], [reach - LIP_WIDTH, tab + lip], [reach - LIP_WIDTH, tab], [0.0, tab]]
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, middle_of, named, size_of};
    use super::*;

    #[test]
    fn the_board_has_a_slot_for_each_place_of_a_hook() {
        let pieces = built(&MAKER, &[("columns", 5.0), ("rows", 4.0)]).unwrap();
        assert_eq!(named(&pieces, "Board").cuts().len(), 20);
    }

    #[test]
    fn the_rows_are_shifted_half_a_step_one_from_the_next() {
        let pieces = built(&MAKER, &[("rows", 2.0), ("pitch_x", 50.0)]).unwrap();
        let cuts = named(&pieces, "Board").cuts();
        let (first, next) = (middle_of(&cuts[0])[0], middle_of(&cuts[4])[0]);
        assert!((next - first - 25.0).abs() < 1e-6, "{first} {next}");
    }

    #[test]
    fn as_many_hooks_as_asked_each_slot_taking_the_tab_and_room_to_let_the_foot_down() {
        let pieces = built(&MAKER, &[("hooks", 7.0), ("tab", 25.0)]).unwrap();
        assert_eq!(named(&pieces, "Hook").count(), 7);
        let slot_height = {
            let cut = &named(&pieces, "Board").cuts()[0];
            cut.iter().map(|p| p[1]).fold(f64::MIN, f64::max) - cut.iter().map(|p| p[1]).fold(f64::MAX, f64::min)
        };
        // The slot is the tab, the drop of the foot and the play, and its reliefs reach a little past it.
        assert!((37.7 - 1e-6..37.7 + 6.0).contains(&slot_height), "{slot_height}");
    }

    #[test]
    fn rows_nearer_than_a_tab_are_refused() {
        let up = built(&MAKER, &[("tab", 80.0), ("pitch_y", 25.0)]);
        assert!(matches!(up, Err(MakerProblem::NoRoom { .. })), "{up:?}");
    }

    #[test]
    fn two_battens_stand_the_board_off_the_wall_each_with_the_screw_hole() {
        let pieces = built(&MAKER, &[]).unwrap();
        let batten = named(&pieces, "Batten");
        assert_eq!(batten.count(), 2);
        assert_eq!(batten.size()[1], named(&pieces, "Board").size()[1]);
        assert_eq!(batten.drills().len() + batten.cuts().len(), 1);
    }

    #[test]
    fn a_hooks_foot_reaches_behind_the_board_and_catches_under_the_slot() {
        let pieces = built(&MAKER, &[("tab", 30.0)]).unwrap();
        let (gap, play, tab, t) = (18.0, 0.2, 30.0, 18.0);
        let outline = named(&pieces, "Hook").outline();
        let bottom = outline.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
        // The foot's own bottom edge runs from the back of the foot to the rear face of the board.
        let along_bottom: Vec<f64> = outline.iter().filter(|p| (p[1] - bottom).abs() < 1e-9).map(|p| p[0]).collect();
        let foot_back = along_bottom.iter().cloned().fold(f64::MAX, f64::min);
        let foot_front = along_bottom.iter().cloned().fold(f64::MIN, f64::max);
        let foot_depth = foot_front - foot_back;
        assert!(foot_depth > 0.0 && foot_depth <= gap, "the foot is {foot_depth} deep, the battens stand the board {gap} off");
        // The stem's underside is the lowest of the hook's body, in front of the board.
        let stem_bottom = outline.iter().filter(|p| p[0] > foot_front + t + 1.0).map(|p| p[1]).fold(f64::MAX, f64::min);
        let drop = stem_bottom - bottom;
        assert!(drop > play / 2.0, "the foot hangs {drop} below the tab");
        // The slot is as tall as the tab and the drop, and the play: the L goes in, then down.
        let slot = size_of(&named(&pieces, "Board").cuts()[0]);
        assert!(slot[1] >= tab + drop + play - 1e-9, "the slot is {} tall, the L needs {}", slot[1], tab + drop + play);
        // Let down until the tab rests on the slot's floor, the foot's bottom is below the floor by the drop less the play.
        assert!(drop - play / 2.0 > 0.0);
    }
}
