//! Home and workshop: things to stand on a desk or a shelf, to hang on a wall, or to use in the workshop.
//! Nothing here is cut at an angle to the board: a board that leans is held by tabs through slots, a
//! stand is one flat profile, and every corner of a box is a joint of fingers at a right angle.

pub(super) mod bird_house;
pub(super) mod book_stand;
pub(in crate::makers) mod carcass;
pub(super) mod clock;
pub(super) mod coin_bank;
pub(super) mod desk_sign;
pub(super) mod drill_gauge;
pub(super) mod drill_stand;
mod engraved_text;
pub(super) mod engraving_frame;
pub(super) mod fat_ball_feeder;
pub(super) mod laptop_stand;
pub(super) mod leaflet_display;
#[cfg(test)]
mod made;
pub(super) mod phone_stand;
pub(super) mod photo_frame;
mod plates;
mod prop;
pub(super) mod ramp;
pub(super) mod shadow_box;
pub(super) mod spool;
mod tabbed_edge;

#[cfg(test)]
mod tests {
    use super::made::{built, built_with_cutter};
    use crate::makers::{catalogue, Family, MakerProblem, SettingKind};

    /// A cutter thin enough for the narrowest slot of a model at its smallest setting, in mm.
    const THIN_CUTTER: f64 = 1.0;

    /// Every length and count of a home model at its smallest, the others at their start values, builds
    /// pieces: no minimum is one the model always refuses.
    #[test]
    fn the_smallest_value_of_every_setting_builds_at_the_others_start() {
        let mut refused: Vec<String> = Vec::new();
        let models = catalogue().iter().filter(|maker| maker.family == Family::Home);
        for maker in models {
            for setting in maker.settings {
                let smallest = match setting.kind() {
                    SettingKind::Length { min, .. } | SettingKind::Angle { min, .. } => *min,
                    SettingKind::Count { min, .. } => *min as f64,
                    _ => continue,
                };
                let result = built(maker, &[(setting.key(), smallest)]);
                // A size the 6 mm cutter cannot cut is not one the model always refuses: a thin cutter makes it.
                let thin_cutter = built_with_cutter(maker, &[(setting.key(), smallest)], THIN_CUTTER);
                let cutter_only = matches!(result, Err(MakerProblem::NarrowerThanCutter { .. })) && thin_cutter.is_ok();
                if let (Err(problem), false) = (result, cutter_only) {
                    refused.push(format!("{} with {} at {smallest}: {problem:?}", maker.key, setting.key()));
                }
            }
        }
        assert!(refused.is_empty(), "{refused:#?}");
    }
}
