//! The limits of every model's settings: no minimum beyond what the geometry needs, and a value too small to build is
//! kept, with the model saying why, never pulled back up.

use super::every_maker::{check_built, ends};
use crate::makers::{catalogue, find, Common, Maker, MakerProblem, Piece, Setting, SettingKind, Values};

/// The smallest a length may be, in mm: just above nothing.
const LEAST_LENGTH: f64 = 0.1;
/// The smallest an angle may be, in degrees.
const LEAST_ANGLE: f64 = 1.0;
/// The fewest fingers an edge takes, whatever is asked.
const FEWEST_FINGERS: usize = 3;

/// The counts that can't go down to 1, with the least each takes and why: a figure going round needs three corners.
const FLOORS: &[(&str, &str, usize, &str)] = &[
    ("polygon_box", "sides", 3, "a box with fewer than three sides has no inside"),
    ("spool", "sides", 3, "a barrel with fewer than three sides has no inside"),
];

/// The least a count of this model may go down to.
fn count_floor(model: &str, key: &str) -> usize {
    if let Some((_, _, least, _)) = FLOORS.iter().find(|(m, k, _, _)| *m == model && *k == key) {
        *least
    } else if key.starts_with("fingers") {
        FEWEST_FINGERS
    } else {
        1
    }
}

#[test]
fn the_settings_of_every_model_go_down_to_what_the_geometry_needs() {
    for maker in catalogue() {
        for setting in maker.settings {
            let (key, kind) = (setting.key(), *setting.kind());
            let fine = match kind {
                SettingKind::Length { min, .. } => min <= LEAST_LENGTH,
                SettingKind::Angle { min, .. } => min <= LEAST_ANGLE,
                SettingKind::Count { min, .. } => min <= count_floor(maker.key, key),
                SettingKind::Check | SettingKind::Choice(_) => true,
            };
            assert!(fine, "{}: {key} has a minimum of {kind:?}", maker.key);
        }
    }
}

/// A floor is kept only where the geometry needs it: each one named is the model's real minimum.
#[test]
fn every_floor_named_is_a_minimum_a_model_has() {
    for (model, key, least, why) in FLOORS {
        let Some(maker) = find(model) else { panic!("no model {model}") };
        let Some(setting) = maker.settings.iter().find(|s| s.key() == *key) else { panic!("{model} has no {key}") };
        assert!(matches!(*setting.kind(), SettingKind::Count { min, .. } if min == *least), "{model}: {key} ({why})");
    }
}

/// What a model builds with one setting at `v`, the others at their start, on an 18 mm board with a 6 mm cutter.
fn built_with(maker: &Maker, setting: &Setting, v: f64) -> Result<Vec<Piece>, MakerProblem> {
    let mut values = Values::starting(maker.settings);
    values.set(setting, v);
    assert_eq!(values.get(setting.key()), v, "{}: {} was pulled back from {v}", maker.key, setting.key());
    maker.pieces(&values, &Common::new(18.0, 6.0, 0.1).with_assembly(maker.assembly))
}

/// Every length, angle and count of every model at its smallest and just above it, the others at their start: the
/// value is kept as typed, and the model builds pieces that are whole or says why it can't.
#[test]
fn a_size_at_its_smallest_is_kept_and_builds_or_says_why() {
    for maker in catalogue() {
        for setting in maker.settings.iter().filter(|s| !matches!(s.kind(), SettingKind::Check | SettingKind::Choice(_))) {
            let [smallest, largest] = ends(setting);
            for v in [smallest, setting.clamp(smallest + (largest - smallest) / 100.0)] {
                if let Ok(pieces) = built_with(maker, setting, v) {
                    check_built(maker, &pieces, &format!("with {} at {v}", setting.key()));
                }
            }
        }
    }
}

/// Sizes well below the minimums the models had: kept, and the model says why it can't be made, in words.
#[test]
fn a_model_too_small_to_build_says_why() {
    let common = Common::new(18.0, 6.0, 0.1);
    let asked = [("desk_sign", "width", 5.0), ("photo_frame", "width", 5.0), ("clock", "radius", 2.0), ("pen_holder", "height", 60.0)];
    for (key, setting, v) in asked {
        let Some(maker) = find(key) else { panic!("no {key}") };
        let Some(s) = maker.settings.iter().find(|s| s.key() == setting) else { panic!("{key} has no {setting}") };
        let mut values = Values::starting(maker.settings);
        values.set(s, v);
        assert_eq!(values.get(setting), v, "{key}: {setting} was pulled back");
        assert!(maker.pieces(&values, &common).is_err(), "{key} with {setting} at {v} still builds");
    }
}

/// Values well below the minimums the models had: each is kept as typed, and the model builds or says why.
#[test]
fn a_size_below_the_old_minimum_is_kept_and_builds_or_says_why() {
    let common = Common::new(18.0, 6.0, 0.1);
    let asked = [
        ("pen_holder", "height", 60.0),
        ("pen_holder", "width", 60.0),
        ("open_box", "width", 50.0),
        ("bird_house", "hole", 12.0),
        ("desk_sign", "width", 40.0),
        ("laptop_stand", "depth", 100.0),
        ("book_stand", "width", 60.0),
        ("wall_rack", "width", 50.0),
    ];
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
