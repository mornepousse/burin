//! Test that a project is written, byte for byte, as it always was.

use super::Doc;
use std::path::Path;

/// A project of testdata/, read and written again, beside its own text. The version is left out:
/// it changes with each release.
fn written_again(name: &str) -> (String, String) {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata").join(name);
    let kept = std::fs::read_to_string(&file).unwrap();
    let again = Doc::from_text(&kept).unwrap_or_else(|_| panic!("{name} opens")).to_text().unwrap();
    (without_version(&kept), without_version(&again))
}

/// A project's text from its first field on, past the format and the version.
fn without_version(text: &str) -> String {
    text.trim_end().split_once("\"job\":").map_or_else(String::new, |(_, rest)| rest.to_string())
}

/// Says where two texts part rather than showing both whole.
fn assert_same(name: &str, (kept, again): (String, String)) {
    assert!(!kept.is_empty(), "{name} holds a project");
    let at = kept.bytes().zip(again.bytes()).take_while(|(a, b)| a == b).count();
    let near = |t: &str| t.get(at.saturating_sub(60)..(at + 60).min(t.len())).unwrap_or_default().to_string();
    assert!(kept == again, "{name} is written another way:\n{}\n{}", near(&kept), near(&again));
}

/// every-field.json has something in every field there is (see testdata/README.md).
#[test]
fn every_field_of_a_project_is_written_byte_for_byte_as_it_was() {
    assert_same("every-field.json", written_again("every-field.json"));
}
