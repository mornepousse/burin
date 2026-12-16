//! Values brought within their settings' limits.

use crate::makers::{catalogue, Setting, SettingKind, Values};

/// The far end of a setting, and a value well past it.
fn past_the_end(setting: &Setting) -> (f64, f64) {
    match *setting.kind() {
        SettingKind::Length { max, .. } | SettingKind::Angle { max, .. } => (max, max + 1000.0),
        SettingKind::Count { max, .. } => (max as f64, max as f64 + 1000.0),
        SettingKind::Check => (1.0, 1000.0),
        SettingKind::Choice(choices) => (choices.len().saturating_sub(1) as f64, 1000.0),
    }
}

#[test]
fn a_value_past_its_limits_is_brought_back() {
    for maker in catalogue() {
        for setting in maker.settings {
            let mut values = Values::starting(maker.settings);
            let (max, past) = past_the_end(setting);
            values.set(setting, past);
            assert_eq!(values.get(setting.key()), max, "{}: {}", maker.key, setting.key());
            values.set(setting, -1000.0);
            assert!(values.get(setting.key()) >= 0.0, "{}: {}", maker.key, setting.key());
            values.set(setting, f64::NAN);
            assert_eq!(values.get(setting.key()), setting.start(), "{}: {}", maker.key, setting.key());
        }
    }
}

#[test]
fn a_value_not_set_is_its_start_and_an_unknown_key_is_nought() {
    let lengths = [Setting::length("long", "Length", 12.5, 0.0, 100.0), Setting::check("on", "Check", true)];
    let values = Values::starting(&lengths);
    assert_eq!(values.get("long"), 12.5);
    assert!(values.on("on"));
    assert_eq!(values.get("nothing"), 0.0);
}

#[test]
fn counts_and_choices_are_whole() {
    let settings = [Setting::count("n", "Count", 3, 1, 9), Setting::choice("c", "Choice", &["A", "B", "C"], 1)];
    let mut values = Values::starting(&settings);
    values.set(&settings[0], 4.6);
    values.set(&settings[1], 1.4);
    assert_eq!((values.count("n"), values.count("c")), (5, 1));
}

#[test]
fn a_setting_with_a_condition_applies_only_with_that_choice() {
    let settings = [
        Setting::choice("shape", "Shape", &["Round", "Square"], 0),
        Setting::length("radius", "Radius", 5.0, 1.0, 50.0).only_when("shape", 0),
        Setting::length("side", "Side", 8.0, 1.0, 50.0).only_when("shape", 1),
        Setting::length("depth", "Depth", 3.0, 1.0, 50.0),
    ];
    let mut values = Values::starting(&settings);
    let applying = |values: &Values| settings.iter().filter(|s| s.applies(values)).map(|s| s.key()).collect::<Vec<_>>();
    assert_eq!(applying(&values), ["shape", "radius", "depth"]);
    values.set(&settings[0], 1.0);
    assert_eq!(applying(&values), ["shape", "side", "depth"]);
    // A hidden setting keeps its value.
    assert_eq!(values.get("radius"), 5.0);
}
