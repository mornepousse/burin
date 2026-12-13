//! Trimming lines and rounding corners with the mouse.

use super::*;
use crate::project::shapes::{fillet_preview, TrimTarget};

#[test]
fn fillet_form_rounds_the_clicked_corner() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([5.0, 5.0], 4.0, 4.0, 0.0))], Prim::Free);
    h.run();
    click(&mut h, "Create fillets");
    let corner = h.state().drawing.view2d.camera.to_screen([3.0, 3.0]);
    click_at(&mut h, corner);
    assert!(h.state().work.doc.vectors[0].paths[0].pts.len() > 10);
}

#[test]
fn trimming_a_ruled_shape_with_the_mouse_leaves_it_in_place() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let plate = h.state_mut().work.doc.add_vector(
        vec![crate::geom::Path::closed(crate::geom::rect([5.0, 5.0], 6.0, 4.0, 0.0))],
        Prim::Rect { c: [5.0, 5.0], w: 6.0, h: 4.0, corner: 0.0 },
    );
    h.state_mut().work.doc.add_vector(vec![crate::geom::Path::open(vec![[5.0, 1.0], [5.0, 9.0]])], Prim::Free);
    let s = h.state_mut();
    assert!(s.add_constraint(Kind::Fixed, &[Elem::Node { v: plate, path: 0, node: 0 }]));
    assert!(s.make_dimension(&[Elem::Seg { v: plate, path: 0, seg: 0 }], DimMode::Smart));
    assert!(s.make_dimension(&[Elem::Seg { v: plate, path: 0, seg: 1 }], DimMode::Smart));
    s.drawing.rules.dim.edit = None;
    h.run();
    click(&mut h, "Trim lines");
    // Click the top side, right of the crossing line, away from any dimension label.
    let at = h.state().drawing.view2d.camera.to_screen([7.0, 7.0]);
    click_at(&mut h, at);
    h.get_all_by_label("Close").next().unwrap().click();
    h.run();
    h.run();
    let a = h.state();
    assert!(!a.drawing.rules.conflict, "{}", a.work.notices.status);
    let v = a.work.doc.vectors.iter().find(|v| v.id() == plate).unwrap();
    let pts: Vec<[f64; 2]> = v.paths.iter().flat_map(|p| p.pts.iter().copied()).collect();
    assert!(pts.iter().any(|p| p[0] == 2.0 && p[1] == 7.0), "the far corner stays: {pts:?}");
    assert!(!pts.iter().any(|p| p[0] == 8.0 && p[1] == 7.0), "the trimmed corner is gone: {pts:?}");
    for p in &pts {
        let on_x = (p[0] - 2.0).abs() < 1e-3 || (p[0] - 8.0).abs() < 1e-3;
        let on_y = (p[1] - 3.0).abs() < 1e-3 || (p[1] - 7.0).abs() < 1e-3;
        assert!(on_x || on_y, "a point left the outline: {p:?}");
    }
}

#[test]
fn holding_the_button_down_on_a_line_trims_it_straight_away() {
    let mut h = trim_setup();
    let at = h.state().drawing.view2d.camera.to_screen([7.0, 5.0]);
    h.hover_at(at);
    h.run();
    h.drag_at(at);
    h.step();
    h.step();
    assert_eq!(right_ends(&h)[1], 5.0, "trimmed while the button is still down");
    // Staying down a long time changes nothing more, and letting go adds nothing.
    h.run_steps(12);
    h.drop_at(at);
    h.run();
    assert_eq!(right_ends(&h), vec![9.0, 5.0, 9.0]);
    assert_eq!(h.state().work.undo.len(), 1);
}

#[test]
fn sweeping_with_the_button_down_trims_every_line_crossed_and_undoes_as_one() {
    let mut h = trim_setup();
    let (from, to) = (h.state().drawing.view2d.camera.to_screen([7.0, 2.0]), h.state().drawing.view2d.camera.to_screen([7.0, 8.0]));
    let before = h.state().work.undo.len();
    drag(&mut h, from, to);
    assert_eq!(right_ends(&h), vec![5.0, 5.0, 5.0], "all three were swept");
    assert_eq!(h.state().work.undo.len(), before + 1, "one sweep is one undo");
    h.state_mut().do_undo();
    h.run();
    assert_eq!(right_ends(&h), vec![9.0, 9.0, 9.0]);
}

#[test]
fn a_quick_click_still_trims_exactly_once() {
    let mut h = trim_setup();
    let at = h.state().drawing.view2d.camera.to_screen([7.0, 5.0]);
    click_at(&mut h, at);
    assert_eq!(right_ends(&h), vec![9.0, 5.0, 9.0]);
    assert_eq!(h.state().work.undo.len(), 1);
    // The piece that is left isn't touched by a click on empty sheet.
    let empty = h.state().drawing.view2d.camera.to_screen([7.0, 6.0]);
    click_at(&mut h, empty);
    assert_eq!(right_ends(&h), vec![9.0, 5.0, 9.0]);
}

#[test]
fn a_sweep_that_starts_on_a_dimension_label_still_trims() {
    let mut h = trim_setup();
    let id = h.state().work.doc.vectors[0].id();
    assert!(h.state_mut().make_dimension(&[Elem::Seg { v: id, path: 0, seg: 0 }], DimMode::Smart));
    h.state_mut().drawing.rules.dim.edit = None;
    h.run();
    let label = h.state().dim_parts(&h.state().work.doc.constraints[0]).unwrap().label;
    let to = h.state().drawing.view2d.camera.to_screen([5.0 + 3.0, 5.0 - 3.0]);
    let place_before = h.state().work.doc.constraints[0].place;
    drag(&mut h, label, to);
    assert_eq!(h.state().work.doc.constraints[0].place, place_before, "the label didn't move");
    assert_eq!(right_ends(&h)[0], 5.0, "and the line it crossed was trimmed");
}

#[test]
fn a_long_press_counts_as_a_click_for_the_other_sheet_tools() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([5.0, 5.0], 4.0, 4.0, 0.0))], Prim::Free);
    h.run();
    click(&mut h, "Create fillets");
    let corner = h.state().drawing.view2d.camera.to_screen([3.0, 3.0]);
    h.hover_at(corner);
    h.run();
    h.drag_at(corner);
    // Let far more than the usual click time go by while the button is down.
    std::thread::sleep(std::time::Duration::from_millis(5));
    h.run_steps(30);
    h.drop_at(corner);
    h.run();
    assert!(h.state().work.doc.vectors[0].paths[0].pts.len() > 10, "the fillet happened");
}

/// The person's report: trim and fillet show what a click would take before it, with a reticle
/// caught on the line or corner.
#[test]
fn trim_and_fillet_show_what_a_click_would_take() {
    let mut h = trim_setup();
    let at = h.state().drawing.view2d.camera.to_screen([7.0, 5.02]);
    h.hover_at(at);
    h.run();
    let (stretch, on, crossed) = TrimTarget::at(&h.state().work.doc.vectors, h.state().work.doc.sight(), [7.0, 5.02], 0.2)
        .map(|t| t.preview())
        .expect("caught on the line");
    assert!(crossed);
    assert!((on[1] - 5.0).abs() < 1e-9, "the reticle sits on the line");
    let xs: Vec<f64> = stretch.iter().map(|p| p[0]).collect();
    assert!(
        (xs.iter().cloned().fold(f64::MAX, f64::min) - 5.0).abs() < 1e-9 && (xs.iter().cloned().fold(0.0, f64::max) - 9.0).abs() < 1e-9,
        "from the crossing to the end: {xs:?}"
    );
    assert_eq!(right_ends(&h)[1], 9.0, "nothing taken by hovering");
    // A square's corner for the fillet.
    let sq = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([15.0, 15.0], 4.0, 4.0, 0.0))], Prim::Free);
    h.state_mut().start_xform(crate::ui::app::Xform::Fillet);
    h.run();
    let (corner, arc) = fillet_preview(
        &h.state().work.doc.vectors,
        h.state().work.doc.sight(),
        &h.state().work.doc.fillets,
        ([13.1, 13.05], 0.3),
        0.5,
        crate::geom::FilletKind::Normal,
    )
    .expect("a corner");
    assert_eq!(corner, [13.0, 13.0]);
    assert!(arc.is_some_and(|a| a.len() > 3));
    h.hover_at(h.state().drawing.view2d.camera.to_screen([13.1, 13.05]));
    h.run();
    assert!(h.state().work.doc.vectors.iter().any(|v| v.id() == sq && v.paths[0].pts.len() == 4), "nothing changed yet");
}

/// The person's request: a second click on a rounded corner puts it back; with another kind or
/// radius set, it's rounded that way instead; and that works later on too (saved, moved).
#[test]
fn a_rounded_corner_is_put_back_or_changed_by_clicking_it_again() {
    let mut h = job_with_square([5.0, 5.0]);
    let sq = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([15.0, 15.0], 4.0, 4.0, 0.0))], Prim::Free);
    let pts = |h: &Harness<'static, App>| h.state().work.doc.vectors.iter().find(|v| v.id() == sq).unwrap().paths[0].pts.clone();
    let square = pts(&h);
    // Rounded, then the same click puts the corner back exactly.
    assert!(h.state_mut().fillet_at([13.05, 13.05], 0.3, 0.5, FilletKind::Normal));
    assert!(pts(&h).len() > 4);
    assert_eq!(h.state().work.doc.fillets.len(), 1);
    assert!(h.state_mut().refillet_at([13.2, 13.2], 0.3, 0.5, FilletKind::Normal));
    assert_eq!(pts(&h), square, "the corner as it was");
    assert!(h.state().work.doc.fillets.is_empty());
    // Rounded again, then a dog-bone chosen: the corner changes to it.
    assert!(h.state_mut().fillet_at([13.05, 13.05], 0.3, 0.5, FilletKind::Normal));
    assert!(h.state_mut().refillet_at([13.2, 13.2], 0.3, 0.3, FilletKind::DogBone));
    assert_eq!(h.state().work.doc.fillets.len(), 1);
    assert_eq!(h.state().work.doc.fillets[0].kind, FilletKind::DogBone);
    // Later: saved and read back, and the shape moved; a click still puts the corner back.
    let text = serde_json::to_string(&h.state().work.doc).unwrap();
    h.state_mut().work.doc = serde_json::from_str(&text).unwrap();
    h.state_mut().work.selection.shapes = vec![sq];
    h.state_mut().work.translate_selected(2.0, 1.0);
    assert!(h.state_mut().refillet_at([15.0, 14.0], 0.4, 0.3, FilletKind::DogBone));
    let moved: Vec<[f64; 2]> = square.iter().map(|p| [p[0] + 2.0, p[1] + 1.0]).collect();
    assert_eq!(pts(&h), moved);
    // The other corners are left alone by a click away from any rounded one.
    assert!(!h.state_mut().refillet_at([30.0, 30.0], 0.3, 0.3, FilletKind::DogBone));
}

/// The person's request: any rounded corner can be put back sharp or rounded another way, not
/// only those Burin rounded: one read from a file, or one rounded and then turned or resized.
#[test]
fn any_rounded_corner_is_put_back_sharp_or_rounded_again() {
    let mut h = job_with_square([5.0, 5.0]);
    // A 4 by 4 square from (11, 11) whose corner at (15, 15) a file rounded by 1, in eight pieces.
    let mut outline = vec![[11.0, 11.0], [15.0, 11.0], [15.0, 14.0]];
    for k in 1..8 {
        let a = k as f64 / 8.0 * std::f64::consts::FRAC_PI_2;
        outline.push([14.0 + a.cos(), 14.0 + a.sin()]);
    }
    outline.extend([[14.0, 15.0], [11.0, 15.0]]);
    let sq = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(outline)], Prim::Free);
    let pts = |h: &Harness<'static, App>| h.state().work.doc.vectors.iter().find(|v| v.id() == sq).unwrap().paths[0].pts.clone();
    assert!(h.state().work.doc.fillets.is_empty(), "Burin has no note of this corner");
    // Another radius set: the corner is rounded that way instead.
    assert!(h.state_mut().refillet_at([14.7, 14.7], 0.3, 0.5, FilletKind::Normal));
    let rounded = pts(&h);
    assert!(rounded.len() > 4 && rounded.iter().all(|p| p[0] <= 15.0 + 1e-9 && p[1] <= 15.0 + 1e-9));
    assert!(rounded.iter().any(|p| (p[0] - 15.0).abs() < 1e-9 && (p[1] - 14.5).abs() < 1e-6), "rounded by 0.5 now");
    // Undone in two steps: the new fillet, then the sharpening.
    h.state_mut().do_undo();
    assert_eq!(pts(&h).len(), 4, "sharp, before the new fillet");
    h.state_mut().do_undo();
    assert_eq!(pts(&h).len(), 12, "the file's corner as it was");
    // The same radius set: the corner is put back sharp.
    assert!(h.state_mut().refillet_at([14.7, 14.7], 0.3, 1.0, FilletKind::Normal));
    assert_eq!(pts(&h), vec![[11.0, 11.0], [15.0, 11.0], [15.0, 15.0], [11.0, 15.0]]);
    assert_eq!(h.state().work.notices.status, "Corner put back sharp.");
    // A sharp corner isn't a rounded one: the click finds nothing to put back.
    assert!(!h.state_mut().refillet_at([15.0, 15.0], 0.3, 1.0, FilletKind::Normal));
}
