//! Tests of the kept output choices.

use super::OutputChoices;

#[test]
fn output_choices_are_kept_and_bad_ones_forgotten() {
    let mine = OutputChoices { corner_slow: true, corner_share: 0.4, blend: true, blend_mm: 0.05 };
    assert_eq!(OutputChoices::from_text(&serde_json::to_string(&mine).unwrap()), mine);
    assert_eq!(OutputChoices::from_text("not json"), OutputChoices::default());
    // A file from before a choice existed keeps the others.
    assert_eq!(OutputChoices::from_text(r#"{"blend": true}"#), OutputChoices { blend: true, ..OutputChoices::default() });
    let odd = OutputChoices::from_text(r#"{"blend_mm": 50.0, "corner_share": 0.0}"#);
    assert_eq!((odd.blend_mm, odd.corner_share), (OutputChoices::default().blend_mm, OutputChoices::default().corner_share));
}
