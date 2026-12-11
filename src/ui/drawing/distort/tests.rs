//! Tests of distorting shapes.

use super::*;
use crate::geom::{bbox, rect, Path};
use crate::project::shapes::at_fraction;
use crate::project::Prim;
use crate::ui::ui_tests::new_job as app;

fn square(a: &mut App) -> u64 {
    a.work.doc.add_vector(vec![Path::closed(rect([5.0, 5.0], 4.0, 4.0, 0.0))], Prim::Free)
}

#[test]
fn a_new_envelope_leaves_the_shape_where_it_was() {
    let mut a = app();
    let s = square(&mut a);
    a.work.selection.shapes = vec![s];
    assert!(a.apply_envelope(EnvelopeKind::BoundingBox));
    let (lo, hi) = bbox(&a.work.doc.vectors[0].paths).unwrap();
    assert!((lo[0] - 3.0).abs() < 1e-9 && (hi[1] - 7.0).abs() < 1e-9, "{lo:?} {hi:?}");
    assert!(a.work.doc.vectors[0].paths[0].pts.len() > 4, "points were added so sides can bend");
}

#[test]
fn moving_a_corner_makes_a_keystone_and_undo_restores_it() {
    let mut a = app();
    let s = square(&mut a);
    a.work.selection.shapes = vec![s];
    a.apply_envelope(EnvelopeKind::BoundingBox);
    a.move_envelope_corner(2, [9.0, 9.0]);
    let v = &a.work.doc.vectors[0];
    assert!(v.paths[0].pts.iter().any(|p| (p[0] - 9.0).abs() < 1e-6 && (p[1] - 9.0).abs() < 1e-6), "the corner went there");
    assert!(v.paths[0].pts.iter().any(|p| (p[0] - 3.0).abs() < 1e-6 && (p[1] - 3.0).abs() < 1e-6), "the opposite one stayed");
    let on_top = at_fraction(&[[3.0, 7.0], [9.0, 9.0]], 0.5);
    assert!(v.paths[0].pts.iter().any(|p| (p[0] - on_top[0]).abs() < 0.2 && (p[1] - on_top[1]).abs() < 0.1), "the top side leans");
    a.bake_envelope();
    assert!(a.drawing.distort.envelope.is_none());
    a.do_undo();
    assert_eq!(a.work.doc.vectors[0].paths[0].pts.len(), 4, "one undo brings the original back");
}

#[test]
fn a_shape_above_one_curve_follows_it() {
    let mut a = app();
    let s = a.work.doc.add_vector(vec![Path::closed(rect([5.0, 6.0], 6.0, 2.0, 0.0))], Prim::Free);
    let curve = a.work.doc.add_vector(vec![Path::open(vec![[1.0, 1.0], [5.0, 3.0], [9.0, 1.0]])], Prim::Free);
    a.work.selection.shapes = vec![s, curve];
    assert!(a.envelope_check(EnvelopeKind::OneCurve).is_ok());
    assert!(a.apply_envelope(EnvelopeKind::OneCurve));
    let pts = &a.work.doc.vectors[0].paths[0].pts;
    let low = pts.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
    assert!((low - 1.0).abs() < 1e-6, "its bottom sits on the curve: {low}");
    let peak = pts.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
    assert!((peak - 5.0).abs() < 0.1, "the top is the height above the curve's middle: {peak}");
    assert_eq!(a.work.selection.shapes, vec![s]);
    assert!(!a.drawing.distort.envelope.as_ref().unwrap().has_handles());
}

#[test]
fn a_shape_between_two_curves_fills_the_space_whichever_way_they_were_drawn() {
    let mut a = app();
    let s = square(&mut a);
    let top = a.work.doc.add_vector(vec![Path::open(vec![[9.0, 9.0], [1.0, 9.0]])], Prim::Free);
    let bottom = a.work.doc.add_vector(vec![Path::open(vec![[1.0, 1.0], [9.0, 1.0]])], Prim::Free);
    a.work.selection.shapes = vec![s, top, bottom];
    assert!(a.apply_envelope(EnvelopeKind::TwoCurves));
    let (lo, hi) = bbox(&a.work.doc.vectors[0].paths).unwrap();
    for (got, want) in [(lo[0], 1.0), (lo[1], 1.0), (hi[0], 9.0), (hi[1], 9.0)] {
        assert!((got - want).abs() < 1e-6, "{lo:?} {hi:?}");
    }
    // Not twisted: the square's first corner is still bottom left.
    assert!((a.work.doc.vectors[0].paths[0].pts[0][0] - 1.0).abs() < 1e-6);
}

#[test]
fn undo_while_distorting_removes_the_handles_too() {
    let mut a = app();
    let s = square(&mut a);
    a.work.selection.shapes = vec![s];
    a.apply_envelope(EnvelopeKind::BoundingBox);
    a.do_undo();
    assert!(a.drawing.distort.envelope.is_none(), "dragging a stale corner would redo the distortion");
    assert_eq!(a.work.doc.vectors[0].paths[0].pts.len(), 4);
}

#[test]
fn leaving_the_form_any_other_way_keeps_the_new_form_and_drops_the_handles() {
    let mut a = app();
    let s = square(&mut a);
    a.work.selection.shapes = vec![s];
    a.start_xform(Xform::Distort);
    a.apply_envelope(EnvelopeKind::BoundingBox);
    a.move_envelope_corner(2, [9.0, 9.0]);
    a.drop_stale_envelope();
    assert!(a.drawing.distort.envelope.is_some(), "still in the form");
    a.drawing.in_hand.form = LeftForm::None;
    a.drop_stale_envelope();
    assert!(a.drawing.distort.envelope.is_none());
    assert!(bbox(&a.work.doc.vectors[0].paths).unwrap().1[0] > 8.9);
}

#[test]
fn the_wrong_selection_is_explained() {
    let mut a = app();
    assert!(a.envelope_check(EnvelopeKind::BoundingBox).unwrap_err().contains("Select the object"));
    assert!(!a.apply_envelope(EnvelopeKind::BoundingBox));
    let s = square(&mut a);
    let t = square(&mut a);
    a.work.selection.shapes = vec![s];
    assert!(a.envelope_check(EnvelopeKind::OneCurve).unwrap_err().contains("one open line"));
    a.work.selection.shapes = vec![s, t];
    assert!(a.envelope_check(EnvelopeKind::OneCurve).unwrap_err().contains("open lines"), "a closed shape can't be the curve");
}
