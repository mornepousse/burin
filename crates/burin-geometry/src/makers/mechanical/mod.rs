//! Mechanical parts: plates, brackets, wheels, beams and panels.

pub(super) mod concave_knob;
mod cutter_reach;
pub(super) mod front_panel;
pub(super) mod gear;
mod gear_profile;
pub(super) mod hole_pattern;
pub(super) mod joined_panel;
mod knob_centre;
pub(super) mod l_beam;
mod motor_frame;
pub(super) mod motor_mount;
pub(super) mod pulley;
mod stadium;
pub(super) mod wavy_knob;
pub(super) mod z_beam;

#[cfg(test)]
mod tests {
    use crate::makers::{catalogue, Common, Family, SettingKind, Values};

    /// Every length and count of a mechanical model at its smallest, the others at their start values, builds
    /// pieces with a 6 mm cutter: no minimum is one the model always refuses.
    #[test]
    fn the_smallest_value_of_every_setting_builds_at_the_others_start() {
        let common = Common::new(18.0, 6.0, 0.1);
        let mut refused: Vec<String> = Vec::new();
        for maker in catalogue().iter().filter(|maker| maker.family == Family::Mechanical) {
            for setting in maker.settings {
                let smallest = match setting.kind() {
                    SettingKind::Length { min, .. } | SettingKind::Angle { min, .. } => *min,
                    SettingKind::Count { min, .. } => *min as f64,
                    _ => continue,
                };
                let mut values = Values::starting(maker.settings);
                values.set(setting, smallest);
                if let Err(problem) = maker.pieces(&values, &common) {
                    refused.push(format!("{} with {} at {smallest}: {problem:?}", maker.key, setting.key()));
                }
            }
        }
        assert!(refused.is_empty(), "{refused:#?}");
    }

    /// The same at the other end: every length and count at its largest gives pieces or says why not, and
    /// nothing stops, with 6 mm and with 12 mm cutters.
    #[test]
    fn the_largest_value_of_every_setting_gives_pieces_or_a_problem() {
        for cutter in [6.0, 12.0] {
            let common = Common::new(18.0, cutter, 0.1);
            for maker in catalogue().iter().filter(|maker| maker.family == Family::Mechanical) {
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

    /// A cutter too big for the smallest things the models make is refused by name, never drawn.
    #[test]
    fn a_cutter_of_12_refuses_what_it_cannot_cut_and_nothing_stops() {
        let common = Common::new(18.0, 12.0, 0.1);
        let mut refused = 0;
        for maker in catalogue().iter().filter(|maker| maker.family == Family::Mechanical) {
            if maker.pieces(&Values::starting(maker.settings), &common).is_err() {
                refused += 1;
            }
        }
        assert!(refused >= 5, "{refused} models refused");
    }
}
