//! The saved-project format: every released version still opens, and newer ones are refused.

use super::*;
use crate::project::{Doc, Prim, Unreadable, FORMAT};
use std::path::Path;

/// testdata/: one invented project per released version, never a real job.
fn testdata() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata")
}

/// A small invented project: a circle cut round, a rectangle pocketed, and a text.
fn sample() -> App {
    let mut a = App::for_tests();
    a.new_file();
    a.confirm_job();
    let circle = Prim::Circle { c: [3.0, 3.0], r: 1.5 };
    let round = a.work.doc.add_vector(circle.paths(), circle);
    let rect = Prim::Rect { c: [7.0, 6.0], w: 3.0, h: 2.0, corner: 0.25 };
    let pocket = a.work.doc.add_vector(rect.paths(), rect);
    let text = Prim::Text { at: [2.0, 8.0], height: 0.8, text: "Burin".into(), style: Default::default() };
    a.work.doc.add_vector(text.paths(), text);
    a.work.selection.shapes = vec![round];
    a.start_op(toolpath::OpKind::Profile);
    a.calculate_op();
    a.work.selection.shapes = vec![pocket];
    a.start_op(toolpath::OpKind::Pocket);
    a.calculate_op();
    a.work.doc.notes = "An invented project for the file format tests.".into();
    a
}

/// Writes this version's sample, once per release:
/// BURIN_WRITE_SAMPLE=1 cargo test --release write_the_sample -- --ignored
/// (BURIN_WRITE_SAMPLE=unstamped writes it as files were before format numbers.)
#[test]
#[ignore = "generator: set BURIN_WRITE_SAMPLE=1 to write this version's sample project into testdata/"]
fn write_the_sample_project_of_this_version() {
    let Ok(how) = std::env::var("BURIN_WRITE_SAMPLE") else { return };
    let a = sample();
    let text = if how == "unstamped" { serde_json::to_string(&a.work.doc).unwrap() } else { a.work.doc.to_text().unwrap() };
    let file = testdata().join(format!("project-{}.burin", env!("CARGO_PKG_VERSION")));
    std::fs::create_dir_all(testdata()).unwrap();
    std::fs::write(&file, text).unwrap();
}

#[test]
fn every_sample_project_of_a_released_version_still_opens() {
    let mut seen = 0;
    for entry in std::fs::read_dir(testdata()).expect("testdata/ is in the repository") {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "burin") {
            continue;
        }
        let mut a = App::for_tests();
        a.open_path(path.clone()).unwrap_or_else(|why| panic!("{why}"));
        let name = path.display();
        assert_eq!(a.work.doc.vectors.len(), 3, "{name}");
        assert!(a.work.doc.vectors.iter().any(|v| matches!(v.prim(), Prim::Text { text, .. } if text == "Burin")), "{name}");
        assert_eq!(a.work.doc.toolpaths.len(), 2, "{name}");
        for tp in &a.work.doc.toolpaths {
            assert!(tp.moves().iter().any(|m| !m.rapid), "{name}: {} is worked out again", tp.op.name);
        }
        assert!(a.work.doc.notes.contains("invented"), "{name}");
        seen += 1;
    }
    assert!(seen >= 1, "no sample project in testdata/");
}

#[test]
fn a_saved_project_says_its_format_and_who_wrote_it_first() {
    let text = sample().work.doc.to_text().unwrap();
    assert!(text.starts_with(&format!("{{\"format\":1,\"written_by\":\"{}\",", env!("CARGO_PKG_VERSION"))), "{}", &text[..80]);
    let back = Doc::from_text(&text).unwrap();
    assert_eq!(back.vectors.len(), 3);
}

#[test]
fn a_project_from_a_newer_burin_is_refused_with_a_reason() {
    let text = sample().work.doc.to_text().unwrap().replacen("\"format\":1", &format!("\"format\":{}", FORMAT + 1), 1).replacen(
        env!("CARGO_PKG_VERSION"),
        "99.0.0",
        1,
    );
    let why = Doc::from_text(&text).unwrap_err();
    assert_eq!(why, Unreadable::Newer { format: FORMAT + 1, written_by: "99.0.0".into() });
    let said = why.say(Path::new("job.burin"));
    assert!(said.contains("99.0.0") && said.contains("newer"), "{said}");
    // And the project open stays as it was.
    let mut a = sample();
    let file = std::env::temp_dir().join(format!("burin-newer-{}.burin", std::process::id()));
    std::fs::write(&file, &text).unwrap();
    assert!(a.open_path(file.clone()).unwrap_err().contains("newer"));
    assert_eq!(a.work.doc.toolpaths.len(), 2);
    let _ = std::fs::remove_file(file);
}

#[test]
fn files_from_before_format_numbers_and_other_files_are_told_apart() {
    let old = serde_json::to_string(&sample().work.doc).unwrap();
    assert!(Doc::from_text(&old).is_ok(), "a file with no format number is format 0");
    assert_eq!(Doc::from_text("not a project").unwrap_err(), Unreadable::NotAProject);
    assert_eq!(Doc::from_text("{\"format\":1}").unwrap_err(), Unreadable::NotAProject);
}
