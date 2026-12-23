//! Tests of catching points.

use super::*;
use crate::geom::{rect, Path};
use crate::project::{Doc, Guide, Prim, Units};
use crate::ui::app::App;

fn app() -> App {
    let mut a = crate::ui::ui_tests::new_job();
    a.drawing.view2d.camera.scale = 50.0;
    a.drawing.view2d.snap = false;
    a
}

fn near(p: P, x: f64, y: f64) {
    assert!((p[0] - x).abs() < 1e-6 && (p[1] - y).abs() < 1e-6, "{p:?} is not {x},{y}");
}

fn square(a: &mut App, c: P) -> u64 {
    a.work.doc.add_vector(vec![Path::closed(rect(c, 2.0, 2.0, 0.0))], Prim::Free)
}

#[test]
fn corners_and_midpoints_of_a_shape_catch_the_pointer() {
    let mut a = app();
    square(&mut a, [3.3, 3.3]);
    let corner = a.smart_snap([2.33, 2.33]).unwrap();
    assert_eq!(corner.kind, SnapKind::Point);
    near(corner.at, 2.3, 2.3);
    let mid = a.smart_snap([3.33, 2.33]).unwrap();
    assert_eq!(mid.kind, SnapKind::Middle);
    near(mid.at, 3.3, 2.3);
}

#[test]
fn circles_catch_on_their_centre_and_quarters_not_their_many_small_sides() {
    let mut a = app();
    a.work.doc.add_vector(vec![Path::closed(geom::circle([3.3, 3.3], 1.0))], Prim::Free);
    let c = a.smart_snap([3.32, 3.28]).unwrap();
    assert_eq!(c.kind, SnapKind::Center);
    near(c.at, 3.3, 3.3);
    let q = a.smart_snap([4.32, 3.32]).unwrap();
    assert_eq!(q.kind, SnapKind::Point);
    near(q.at, 4.3, 3.3);
    // Part way round is only "on the shape".
    let (x, y) = (3.3 + 45f64.to_radians().cos(), 3.3 + 45f64.to_radians().sin());
    assert_eq!(a.smart_snap([x + 0.02, y + 0.02]).unwrap().kind, SnapKind::Edge);
}

#[test]
fn where_two_shapes_cross_is_caught() {
    let mut a = app();
    a.work.doc.add_vector(vec![Path::open(vec![[1.3, 3.3], [7.7, 3.3]])], Prim::Free);
    a.work.doc.add_vector(vec![Path::open(vec![[3.7, 1.3], [3.7, 7.7]])], Prim::Free);
    let hit = a.smart_snap([3.75, 3.35]).unwrap();
    assert_eq!(hit.kind, SnapKind::Crossing);
    near(hit.at, 3.7, 3.3);
}

#[test]
fn points_beat_midpoints_and_midpoints_beat_the_edge() {
    let mut a = app();
    a.work.doc.add_vector(vec![Path::open(vec![[1.3, 3.3], [1.5, 3.3], [7.7, 3.3]])], Prim::Free);
    // Close to the line's middle section: its midpoint, not the edge.
    assert_eq!(a.smart_snap([4.61, 3.31]).unwrap().kind, SnapKind::Middle);
    assert_eq!(a.smart_snap([6.0, 3.32]).unwrap().kind, SnapKind::Edge);
}

#[test]
fn lining_up_with_a_far_point_is_offered_on_each_axis() {
    let mut a = app();
    square(&mut a, [3.3, 3.3]);
    // Straight above the square's top left corner, far from anything.
    let hit = a.smart_snap([2.32, 7.77]).unwrap();
    assert_eq!(hit.kind, SnapKind::Aligned);
    near(hit.at, 2.3, 7.77);
    assert!((hit.along[0].unwrap()[0] - 2.3).abs() < 1e-9, "{:?}", hit.along);
    // Level with one point and above another: both at once.
    square(&mut a, [7.7, 7.7]);
    let both = a.smart_snap([2.32, 6.72]).unwrap();
    near(both.at, 2.3, 6.7);
    assert!(both.along[0].is_some() && both.along[1].is_some());
}

#[test]
fn the_sheet_has_points_too() {
    let a = app();
    let c = a.smart_snap([5.02, 4.98]).unwrap();
    assert_eq!(c.kind, SnapKind::Center);
    near(c.at, 5.0, 5.0);
    near(a.smart_snap([0.03, 0.03]).unwrap().at, 0.0, 0.0);
}

#[test]
fn nothing_close_means_no_catch_and_the_reach_follows_the_zoom() {
    let mut a = app();
    square(&mut a, [3.3, 3.3]);
    assert!(a.smart_snap([8.13, 7.27]).is_none());
    a.drawing.view2d.camera.scale = 500.0;
    assert_eq!(a.smart_snap([2.33, 2.33]).map(|h| h.kind), None, "30 thousandths is 15 pixels here");
}

#[test]
fn hidden_layers_and_the_switch_turn_it_off() {
    let mut a = app();
    square(&mut a, [3.3, 3.3]);
    a.drawing.view2d.snap_held_off = true;
    assert!(a.smart_snap([2.33, 2.33]).is_none(), "holding Alt");
    a.drawing.view2d.snap_held_off = false;
    a.drawing.view2d.snap_shapes = false;
    assert!(a.smart_snap([2.33, 2.33]).is_none());
    a.drawing.view2d.snap_shapes = true;
    a.work.doc.layers[0].visible = false;
    assert_ne!(a.smart_snap([2.33, 2.33]).map(|h| h.at), Some([2.3, 2.3]));
}

#[test]
fn a_shape_being_moved_does_not_catch_on_itself() {
    let mut a = app();
    let s = square(&mut a, [3.3, 3.3]);
    a.work.selection.shapes = vec![s];
    a.drawing.view2d.drag = Drag::Move { last: [0.0, 0.0], start: [0.0, 0.0] };
    assert!(a.smart_snap([2.33, 2.33]).is_none_or(|h| h.at != [2.3, 2.3]));
    a.drawing.view2d.drag = Drag::None;
    near(a.smart_snap([2.33, 2.33]).unwrap().at, 2.3, 2.3);
}

#[test]
fn guides_catch_alone_and_where_they_cross() {
    let mut a = app();
    a.work.doc.guides.push(Guide::straight(true, 2.3));
    let one = a.smart_snap([2.33, 7.77]).unwrap();
    assert_eq!(one.kind, SnapKind::Guide);
    near(one.at, 2.3, 7.77);
    a.work.doc.guides.push(Guide::straight(false, 7.7));
    let both = a.smart_snap([2.33, 7.73]).unwrap();
    assert_eq!(both.kind, SnapKind::Guide);
    near(both.at, 2.3, 7.7);
    a.drawing.view2d.guides_shown = false;
    assert!(a.smart_snap([2.33, 7.77]).is_none());
    a.drawing.view2d.guides_shown = true;
    a.drawing.view2d.snap_shapes = false;
    assert_eq!(a.smart_snap([2.33, 7.77]).unwrap().kind, SnapKind::Guide, "guides work on their own");
}

#[test]
fn the_grid_only_decides_what_nothing_else_has() {
    let mut a = app();
    a.drawing.view2d.snap = true;
    let step = a.drawing.view2d.grid_steps().0;
    a.work.doc.guides.push(Guide::straight(true, 2.3));
    let p = a.snapped([2.33, 7.77]);
    assert!((p[0] - 2.3).abs() < 1e-9, "the guide decides X: {p:?}");
    assert!(((p[1] / step).round() * step - p[1]).abs() < 1e-9, "the grid decides Y: {p:?}");
    let free = a.snapped([7.13, 7.19]);
    assert!(((free[0] / step).round() * step - free[0]).abs() < 1e-9);
}

#[test]
fn guides_follow_a_change_of_units_and_saving() {
    let mut a = app();
    a.work.doc.guides.push(Guide::straight(false, 2.0));
    let back: Doc = serde_json::from_str(&serde_json::to_string(&a.work.doc).unwrap()).unwrap();
    assert_eq!(back.guides, a.work.doc.guides);
    a.work.doc.set_units(Units::Mm);
    assert!((a.work.doc.guides[0].at - 50.8).abs() < 1e-9);
}

/// The person's report: on very small shapes the pointer was held on the grid. Alt frees it from
/// the grid too, not only from the shapes and guides.
#[test]
fn holding_alt_frees_the_pointer_from_the_grid() {
    let mut a = app();
    a.drawing.view2d.snap = true;
    a.drawing.view2d.grid_spacing = 1.0;
    a.drawing.view2d.camera.scale = 5.0;
    near(a.snapped([1.234, 2.345]), 1.0, 2.0);
    a.drawing.view2d.snap_held_off = true;
    near(a.snapped([1.234, 2.345]), 1.234, 2.345);
}

/// A set grid spacing, zoomed in until one step is wide on the screen, is cut finer (halves,
/// fifths, tenths... of it) so small shapes can still be drawn on the grid; zoomed out it is the
/// spacing set.
#[test]
fn a_set_grid_is_cut_finer_when_zoomed_in() {
    let mut a = app();
    a.work.doc.job.units = Units::Mm;
    a.drawing.view2d.grid_spacing = 10.0;
    a.drawing.view2d.camera.scale = 3.0;
    assert_eq!(a.drawing.view2d.grid_steps().0, 10.0, "30 pixels a step: as set");
    a.drawing.view2d.camera.scale = 50.0;
    let step = a.drawing.view2d.grid_steps().0;
    assert!(step <= 1.0 && step * 50.0 >= 8.0, "{step}");
    assert!(((10.0 / step).round() - 10.0 / step).abs() < 1e-9, "{step} goes into the set spacing");
    assert_eq!(a.drawing.view2d.grid_steps().1, 10.0, "the set spacing stays the bold lines");
    a.drawing.view2d.snap = true;
    let zero = a.work.doc.job.origin();
    let p = a.snapped([zero[0] + 3.33, zero[1] + 4.44]);
    let on = |v: f64| (((v / step).round() * step) - v).abs() < 1e-9;
    assert!(on(p[0] - zero[0]) && on(p[1] - zero[1]) && (p[0] - zero[0] - 3.33).abs() < step, "{p:?}");
}

/// With no spacing set, the grid follows the zoom, a step 8 pixels or more apart (the person
/// found 16 too coarse).
#[test]
fn the_grid_that_follows_the_zoom_is_fine() {
    let mut a = app();
    for scale in [3.0, 50.0, 500.0] {
        a.drawing.view2d.camera.scale = scale;
        let fine = geom::nice_step(8.0 / scale as f64);
        assert_eq!(a.drawing.view2d.grid_steps(), (fine, fine * 5.0));
    }
}
