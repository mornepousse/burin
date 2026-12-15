//! Several projects open at once, one tab each.

use super::*;

fn with_a_square(a: &mut App, at: [f64; 2]) {
    a.work.doc.add_vector(vec![Path::closed(geom::rect(at, 2.0, 2.0, 0.0))], Prim::Free);
    a.work.dirty = true;
}

#[test]
fn a_new_project_beside_one_with_shapes_keeps_both_in_tabs() {
    let mut a = working();
    with_a_square(&mut a, [3.0, 3.0]);
    a.keep_in_a_tab();
    a.new_file();
    assert_eq!(a.files.open.count(), 2);
    assert!(a.work.doc.vectors.is_empty());
    a.go_to_tab(0);
    assert_eq!(a.work.doc.vectors.len(), 1, "the first project comes back with its square");
    assert!(a.work.dirty, "and still not saved");
    a.go_to_tab(1);
    assert!(a.work.doc.vectors.is_empty());
}

#[test]
fn a_blank_project_is_replaced_without_a_tab() {
    let mut a = working();
    a.keep_in_a_tab();
    assert_eq!(a.files.open.count(), 1);
}

#[test]
fn closing_a_tab_shows_the_next_and_the_last_goes_to_the_first_screen() {
    let mut a = working();
    with_a_square(&mut a, [3.0, 3.0]);
    a.keep_in_a_tab();
    a.new_file();
    with_a_square(&mut a, [5.0, 5.0]);
    a.close_tab();
    assert_eq!(a.files.open.count(), 1);
    assert_eq!(a.work.doc.vectors.len(), 1);
    a.close_tab();
    assert_eq!(a.layout.screen, Screen::Start);
}
