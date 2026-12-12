//! The sample project.

use super::*;

#[test]
fn the_sample_project_is_complete() {
    let mut a = App::for_tests();
    a.load_sample();
    assert_eq!(a.work.doc.vectors.len(), 3);
    assert_eq!(a.work.doc.components.len(), 2);
    assert_eq!(a.work.doc.toolpaths.len(), 3);
    assert!(a.gcode_text(None).unwrap().contains("Toolpath: Profile 1"));
}
