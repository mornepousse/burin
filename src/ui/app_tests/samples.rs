//! The sample project and the clipart shapes.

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

#[test]
fn every_clipart_shape_is_closed_and_has_area() {
    for name in CLIPART {
        let p = clipart_shape(name);
        assert!(p[0].closed && geom::signed_area(&p[0].pts).abs() > 0.2, "{name}");
    }
}
