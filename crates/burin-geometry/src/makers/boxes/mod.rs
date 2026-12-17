//! Boxes: open, closed, with lids and drawers, their pieces jointed with fingers, held by tabs in slots, or
//! (where walls meet at an angle) standing side by side.

pub(super) mod angled_box;
pub(super) mod drawer;
pub(super) mod electronics_box;
mod footprint;
pub(super) mod half_box;
#[cfg(test)]
mod made;
mod mirrored;
pub(super) mod notes_holder;
pub(super) mod open_box;
pub(super) mod polygon_box;
mod polygon_walls;
mod room;
pub(super) mod sliding_lid_box;
pub(super) mod stackable_crate;
pub(super) mod two_part_box;
pub(super) mod uneven_box;

#[cfg(test)]
mod tests {
    use super::made::{built, built_with_cutter};
    use crate::makers::{catalogue, Assembly, Common, Family, Handle, Maker, SettingKind, Values};

    /// The models of this family that this task made: the open-front box was made before them, and its smallest
    /// sizes are refused by its own tests.
    fn the_others() -> impl Iterator<Item = &'static Maker> {
        catalogue().iter().filter(|maker| maker.family == Family::Boxes && maker.key != "open_box")
    }

    /// Every length and count of a box at its smallest, the others at their start values, builds pieces: no
    /// minimum is one the model always refuses.
    #[test]
    fn the_smallest_value_of_every_setting_builds_at_the_others_start() {
        let mut refused: Vec<String> = Vec::new();
        for maker in the_others() {
            for setting in maker.settings {
                let smallest = match setting.kind() {
                    SettingKind::Length { min, .. } | SettingKind::Angle { min, .. } => *min,
                    SettingKind::Count { min, .. } => *min as f64,
                    _ => continue,
                };
                if let Err(problem) = built(maker, &[(setting.key(), smallest)]) {
                    refused.push(format!("{} with {} at {smallest}: {problem:?}", maker.key, setting.key()));
                }
            }
        }
        assert!(refused.is_empty(), "{refused:#?}");
    }

    /// The same at the other end: every length and count at its largest gives pieces or says why not, and nothing
    /// stops, with 6 mm and with 12 mm cutters.
    #[test]
    fn the_largest_value_of_every_setting_gives_pieces_or_a_problem() {
        for cutter in [6.0, 12.0] {
            let common = Common::new(18.0, cutter, 0.1);
            for maker in the_others() {
                for setting in maker.settings {
                    let largest = match setting.kind() {
                        SettingKind::Length { max, .. } | SettingKind::Angle { max, .. } => *max,
                        SettingKind::Count { max, .. } => *max as f64,
                        _ => continue,
                    };
                    let mut values = Values::starting(maker.settings);
                    values.set(setting, largest);
                    let _ = maker.pieces(&values, &common);
                }
            }
        }
    }

    /// A cutter of 12 mm at the start values gives pieces or a problem, never a stop, for every box.
    #[test]
    fn a_cutter_of_12_gives_pieces_or_a_problem() {
        for maker in the_others() {
            let _ = built_with_cutter(maker, &[], 12.0);
        }
    }

    /// A model that says it takes handles takes them where it has the room: its walls at the start values take a hand
    /// hole, or the refusal names the piece.
    #[test]
    fn the_models_that_take_handles_take_a_hand_hole_at_their_start_values() {
        let assembly = Assembly::glued().with_handle(Handle::HandHole { width: 60.0, height: 24.0 });
        let common = Common::new(18.0, 6.0, 0.1).with_assembly(assembly);
        for maker in the_others().filter(|maker| maker.joints.has_handles()) {
            let pieces = maker.pieces(&Values::starting(maker.settings), &common);
            assert!(pieces.is_ok(), "{}: {pieces:?}", maker.key);
            let with_holes = pieces.map(|pieces| pieces.iter().any(|piece| !piece.cuts().is_empty())).unwrap_or(false);
            assert!(with_holes, "{} declares handles and has none", maker.key);
        }
    }

    /// A model that says it can stack takes feet and recesses at its start values.
    #[test]
    fn the_models_that_stack_take_feet_at_their_start_values() {
        let common = Common::new(18.0, 6.0, 0.1).with_assembly(Assembly::glued().with_stackable(true));
        for maker in the_others().filter(|maker| maker.stackable) {
            let stacked = maker.pieces(&Values::starting(maker.settings), &common);
            let plain = built(maker, &[]);
            assert!(stacked.is_ok() && plain.is_ok(), "{}: {stacked:?}", maker.key);
            assert_ne!(format!("{stacked:?}"), format!("{plain:?}"), "{} declares it stacks and does not change", maker.key);
        }
    }

    /// A model that says it has no fingers has none: nothing to put screws in.
    #[test]
    fn the_models_without_fingers_take_no_screw_holes() {
        let common = Common::new(18.0, 6.0, 0.1).with_assembly(Assembly::glued().with_screws(3.5));
        for maker in the_others().filter(|maker| !maker.joints.has_fingers()) {
            let pieces = maker.pieces(&Values::starting(maker.settings), &common).unwrap_or_default();
            assert!(pieces.iter().all(|piece| piece.drills().is_empty()), "{} has screw holes", maker.key);
        }
    }
}
