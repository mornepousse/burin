//! A board with rows of slots to hang hooks from, the rows shifted half a step from one to the next,
//! and the hooks: each a small board with a lip at its end and a tab that goes through a slot of the board.

use super::back::{level, Back, SIDE};
use super::hanging::{Hanging, HANG_HOLE, HANG_SINK};
use super::rib::Rib;
use super::room::cutter_fits;
use crate::makers::{Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// The least wood left between two slots, in mm.
const WEB: f64 = 6.0;
/// The width of a hook's lip, in mm.
const LIP_WIDTH: f64 = 14.0;

/// The board's settings; lengths in mm. The tab is the height of a hook's tab, so of a slot.
const SETTINGS: &[Setting] = &[
    Setting::count("columns", "Slots in a row", 4, 2, 10),
    Setting::count("rows", "Rows", 3, 1, 10),
    Setting::length("pitch_x", "Space between slots along a row", 45.0, 30.0, 120.0),
    Setting::length("pitch_y", "Space between rows", 55.0, 25.0, 150.0),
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
    about: "A board for the wall with rows of slots, and hooks that can be put in any of them to hang tools.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    build,
};

/// The board and the hook.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let (t, play) = (common.thickness(), common.play());
    let (pitch_x, pitch_y, tab) = (values.get("pitch_x"), values.get("pitch_y"), values.get("tab"));
    let (reach, lip) = (values.get("reach"), values.get("lip"));
    let (columns, rows) = (values.count("columns"), values.count("rows"));
    cutter_fits("A notch", reach - LIP_WIDTH, common)?;
    let slot_width = t + play;
    if pitch_x < slot_width + WEB || pitch_y < tab + play + WEB {
        return Err(MakerProblem::NoRoom { what: "The slots are too near each other" });
    }
    let body = vec![[0.0, 0.0], [reach, 0.0], [reach, tab + lip], [reach - LIP_WIDTH, tab + lip], [reach - LIP_WIDTH, tab], [0.0, tab]];
    let hook = Rib::new("Hook", body);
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
    let content = (rows - 1) as f64 * pitch_y + tab + play;
    let board = Back::new(width, content).named("Board").with_cuts(cuts).piece(&Hanging::of(values), common)?;
    Ok(vec![board, hook.piece(common).copies(values.count("hooks"))])
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, middle_of, named};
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
    fn as_many_hooks_as_asked_each_with_a_tab_as_tall_as_the_slot() {
        let pieces = built(&MAKER, &[("hooks", 7.0), ("tab", 25.0)]).unwrap();
        assert_eq!(named(&pieces, "Hook").count(), 7);
        let slot_height = {
            let cut = &named(&pieces, "Board").cuts()[0];
            cut.iter().map(|p| p[1]).fold(f64::MIN, f64::max) - cut.iter().map(|p| p[1]).fold(f64::MAX, f64::min)
        };
        // The slot is the tab and the play, and its reliefs reach a little past it.
        assert!((25.2 - 1e-6..25.2 + 6.0).contains(&slot_height), "{slot_height}");
    }

    #[test]
    fn rows_nearer_than_a_tab_are_refused() {
        let up = built(&MAKER, &[("tab", 80.0), ("pitch_y", 25.0)]);
        assert!(matches!(up, Err(MakerProblem::NoRoom { .. })), "{up:?}");
    }
}
