//! Tests of project templates.

use super::*;

#[test]
fn a_template_starts_a_project_of_its_own() {
    let mut a = crate::ui::ui_tests::new_job();
    a.work.doc.job.set_width(321.0);
    a.work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([2.0, 2.0], 1.0, 1.0, 0.0))], crate::project::Prim::Free);
    assert!(a.keep_template("  ").is_err(), "a name is needed");
    a.keep_template("Door: 1/2").expect("kept");
    let path = templates().into_iter().find(|p| title(p) == "Door 12").expect("in the list");
    let mut b = crate::ui::ui_tests::new_job();
    b.start_from(path.clone());
    assert_eq!((b.work.doc.job.width(), b.work.doc.vectors.len()), (321.0, 1), "{}", b.work.notices.status);
    assert_eq!((b.work.path.clone(), b.work.dirty), (None, false));
    assert!(!b.files.recent.contains(&path));
    std::fs::remove_file(path).unwrap();
}
