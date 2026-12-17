//! Steps on the wall for tools that stand in holes, such as screwdrivers: shelves one above the other,
//! each shorter than the one under it, so that every step shows a strip with its row of holes. Each shelf is
//! held by a tab through a slot in the back.

use super::back::{level, Back};
use super::hanging::{Hanging, HANG_HOLE, HANG_SINK};
use super::shelf::{blank, slots};
use crate::makers::storage::holes::with_hole;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// The names of the steps, from the lowest. The most steps a staircase has is the length of this table.
const STEP_NAMES: [&str; 8] = ["Step 1", "Step 2", "Step 3", "Step 4", "Step 5", "Step 6", "Step 7", "Step 8"];
/// The board left between the end of a step and its first hole, and between a hole and the front edge, in mm.
const EDGE: f64 = 6.0;
/// The board left beside the outermost holes of a step, in mm.
const SIDES: f64 = 15.0;

/// The stairs' settings; lengths in mm. The run is how far each step reaches past the one above it.
const SETTINGS: &[Setting] = &[
    Setting::length("width", "Width", 200.0, 88.0, 800.0),
    Setting::count("steps", "Steps", 4, 2, STEP_NAMES.len()),
    Setting::length("run", "Depth of a step", 35.0, 22.0, 100.0),
    Setting::length("rise", "Space between steps", 45.0, 25.0, 150.0),
    Setting::count("holes", "Holes in a step", 4, 1, 12),
    Setting::length("hole", "Hole diameter", 10.0, 3.0, 40.0),
    Setting::length("blade", "Length of the longest blade", 40.0, 10.0, 150.0),
    HANG_HOLE,
    HANG_SINK,
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "wall_stairs",
    family: Family::Wall,
    name: "Wall Stairs",
    about: "Steps for the wall, each reaching out a little further than the one above, with a row of holes for screwdrivers. A blade hangs in the space between two steps, so it must be shorter than that space.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The back and the steps.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let t = common.thickness();
    let (width, run, rise, hole) = (values.get("width"), values.get("run"), values.get("rise"), values.get("hole"));
    let (steps, holes) = (values.count("steps"), values.count("holes"));
    if run < hole + 2.0 * EDGE {
        return Err(MakerProblem::NoRoom { what: "The holes don't fit in the strip of a step" });
    }
    // The handle rests on the step, so the blade passes through the step's board before it hangs.
    if values.get("blade") > rise + t {
        return Err(MakerProblem::NoRoom { what: "The blades are longer than the space between steps" });
    }
    let places = hole_places(width, hole, holes)?;
    let levels: Vec<f64> = (0..steps).map(|k| level(k as f64 * (rise + t))).collect();
    let back = Back::new(width, steps as f64 * (rise + t)).with_cuts(slots(width, &levels, common)).piece(&Hanging::of(values), common)?;
    let mut pieces = vec![back];
    for (k, name) in STEP_NAMES.iter().take(steps).enumerate() {
        let depth = run * (steps - k) as f64;
        let plain = Piece::new(name, blank(width, depth, common).outline(common.relief()));
        pieces.push(places.iter().fold(plain, |piece, at| with_hole(piece, [*at, run / 2.0], hole, common)));
    }
    Ok(pieces)
}

/// Where the holes of a step are across it: evenly from one side to the other, or in the middle for one.
fn hole_places(width: f64, hole: f64, holes: usize) -> Result<Vec<f64>, MakerProblem> {
    let (first, last) = (SIDES + hole / 2.0, width - SIDES - hole / 2.0);
    if last < first {
        return Err(MakerProblem::NoRoom { what: "The holes don't fit across a step" });
    }
    if holes == 1 {
        return Ok(vec![width / 2.0]);
    }
    let pitch = (last - first) / (holes - 1) as f64;
    if pitch < hole + EDGE {
        return Err(MakerProblem::NoRoom { what: "Too many holes for a step" });
    }
    Ok((0..holes).map(|k| first + k as f64 * pitch).collect())
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, named};
    use super::*;
    use crate::makers::SettingKind;

    #[test]
    fn each_step_reaches_a_run_further_than_the_one_above() {
        let pieces = built(&MAKER, &[]).unwrap();
        let depths: Vec<f64> = ["Step 1", "Step 2", "Step 3", "Step 4"].iter().map(|n| named(&pieces, n).size()[1] - 18.0).collect();
        assert_eq!(depths, [140.0, 105.0, 70.0, 35.0]);
    }

    #[test]
    fn every_step_has_its_row_of_holes() {
        let pieces = built(&MAKER, &[("holes", 3.0)]).unwrap();
        for name in ["Step 1", "Step 2", "Step 3", "Step 4"] {
            let step = named(&pieces, name);
            assert_eq!(step.cuts().len(), 3, "{name}");
        }
    }

    #[test]
    fn the_back_has_a_slot_for_each_step() {
        let pieces = built(&MAKER, &[("steps", 6.0)]).unwrap();
        assert_eq!(named(&pieces, "Back").cuts().len(), 6);
        assert_eq!(pieces.len(), 7);
    }

    #[test]
    fn the_most_steps_are_as_many_as_there_are_names() {
        let setting = SETTINGS.iter().find(|s| s.key() == "steps").unwrap();
        let SettingKind::Count { max, .. } = *setting.kind() else { panic!("steps is a count") };
        assert_eq!(max, STEP_NAMES.len());
        let pieces = built(&MAKER, &[("steps", max as f64)]).unwrap();
        assert_eq!(pieces.len(), max + 1);
    }

    #[test]
    fn a_blade_longer_than_the_space_between_steps_is_refused() {
        let refused = built(&MAKER, &[("rise", 45.0), ("blade", 64.0)]);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { what }) if what.contains("blades")), "{refused:?}");
        // The blade crosses the board of the step (18 mm) before it hangs: 45 + 18 is the longest.
        assert!(built(&MAKER, &[("rise", 45.0), ("blade", 63.0)]).is_ok());
    }

    #[test]
    fn holes_wider_than_the_strip_of_a_step_are_refused() {
        let refused = built(&MAKER, &[("hole", 30.0), ("run", 35.0)]);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }
}
