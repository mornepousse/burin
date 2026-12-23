//! The limits of the jointed models' settings: no minimum beyond what the geometry needs, and a value too small to
//! build is kept, with the model saying why, never pulled back up.

use super::every_maker::check_built;
use crate::makers::{catalogue, find, Common, SettingKind, Values};

/// The smallest a length of a jointed model may be, in mm: just above nothing.
const LEAST_LENGTH: f64 = 0.1;
/// The smallest an angle of a jointed model may be, in degrees.
const LEAST_ANGLE: f64 = 1.0;
/// The fewest fingers an edge takes, whatever is asked.
const FEWEST_FINGERS: usize = 3;

#[test]
fn the_settings_of_jointed_models_go_down_to_what_the_geometry_needs() {
    for maker in catalogue().iter().filter(|m| m.joints.has_fingers()) {
        for setting in maker.settings {
            let (key, kind) = (setting.key(), *setting.kind());
            let fine = match kind {
                SettingKind::Length { min, .. } => min <= LEAST_LENGTH,
                SettingKind::Angle { min, .. } => min <= LEAST_ANGLE,
                SettingKind::Count { min, .. } if key.starts_with("fingers") => min <= FEWEST_FINGERS,
                SettingKind::Count { min, .. } => min <= 1,
                SettingKind::Check | SettingKind::Choice(_) => true,
            };
            assert!(fine, "{}: {key} has a minimum of {kind:?}", maker.key);
        }
    }
}

/// Values well below the minimums the models had: each is kept as typed, and the model builds or says why.
#[test]
fn a_size_below_the_old_minimum_is_kept_and_builds_or_says_why() {
    let common = Common::new(18.0, 6.0, 0.1);
    let asked = [("pen_holder", "height", 60.0), ("pen_holder", "width", 60.0), ("open_box", "width", 50.0), ("bird_house", "hole", 12.0)];
    for (key, setting, v) in asked {
        let Some(maker) = find(key) else { panic!("no {key}") };
        let Some(s) = maker.settings.iter().find(|s| s.key() == setting) else { panic!("{key} has no {setting}") };
        let mut values = Values::starting(maker.settings);
        values.set(s, v);
        assert_eq!(values.get(setting), v, "{key}: {setting} was pulled back");
        if let Ok(pieces) = maker.pieces(&values, &common) {
            check_built(maker, &pieces, &format!("with {setting} at {v}"));
        }
    }
    // A pen holder 60 mm tall has no room for its two plates: it says so, and places nothing.
    let Some(pens) = find("pen_holder") else { panic!("no pen holder") };
    let mut values = Values::starting(pens.settings);
    values.set(&pens.settings[2], 60.0);
    assert!(pens.pieces(&values, &common).is_err());
}
