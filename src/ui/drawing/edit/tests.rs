//! Tests of the shape editing behind the Drawing tab's forms, and of the shape tools' forms.

use crate::geom::{self, circle, corner_points, join_paths, rect, FilletKind, Path, P};
use crate::project::shapes::{FilletPlan, IssueKind};
use crate::project::{Datum, DrawForm, DrawKind, Prim};
use crate::ui::app::*;
use crate::ui::drawing::types::{DimKind, Edge};
use crate::ui::ui_tests::new_job as app;

fn add(a: &mut App, paths: Vec<Path>) -> u64 {
    let id = a.work.doc.add_vector(paths, Prim::Free);
    a.work.selection.shapes.push(id);
    id
}

#[test]
fn move_uses_the_chosen_anchor() {
    let mut a = app();
    add(&mut a, vec![Path::closed(rect([2.0, 2.0], 2.0, 2.0, 0.0))]);
    let mut f = XformForm::new(Xform::Move, &a.work.doc.job);
    f.anchor = Datum::BottomLeft;
    f.absolute = true;
    f.dx = 5.0;
    f.dy = 6.0;
    a.drawing.in_hand.form = LeftForm::Xform(f);
    a.apply_xform();
    let (lo, _) = a.work.selected_bbox().unwrap();
    assert!((lo[0] - 5.0).abs() < 1e-9 && (lo[1] - 6.0).abs() < 1e-9);
}

#[test]
fn rotate_turns_around_the_pivot() {
    let mut a = app();
    add(&mut a, vec![Path::open(vec![[1.0, 0.0], [2.0, 0.0]])]);
    let mut f = XformForm::new(Xform::Rotate, &a.work.doc.job);
    f.pivot = [0.0, 0.0];
    f.angle = 90.0;
    a.drawing.in_hand.form = LeftForm::Xform(f);
    a.apply_xform();
    let p = a.work.doc.vectors[0].paths[0].pts[0];
    assert!(p[0].abs() < 1e-9 && (p[1] - 1.0).abs() < 1e-9);
}

#[test]
fn mirror_can_make_a_copy_and_use_an_edge() {
    let mut a = app();
    add(&mut a, vec![Path::closed(rect([2.0, 2.0], 2.0, 2.0, 0.0))]);
    a.mirror(true, Some(Edge::Right), false, true);
    assert_eq!(a.work.doc.vectors.len(), 2);
    let (lo, hi) = a.work.selected_bbox().unwrap();
    assert!((lo[0] - 3.0).abs() < 1e-9 && (hi[0] - 5.0).abs() < 1e-9);
}

#[test]
fn alignment_to_the_last_selected_shape() {
    let mut a = app();
    let small = add(&mut a, vec![Path::closed(rect([1.0, 1.0], 1.0, 1.0, 0.0))]);
    add(&mut a, vec![Path::closed(rect([6.0, 6.0], 4.0, 4.0, 0.0))]);
    a.align_to_last_center(true, true);
    let bb = geom::bbox(&a.work.doc.vectors.iter().find(|v| v.id() == small).unwrap().paths).unwrap();
    assert!(((bb.0[0] + bb.1[0]) / 2.0 - 6.0).abs() < 1e-9);
    a.align_to_last_edge(Edge::Right, false);
    let bb = geom::bbox(&a.work.doc.vectors.iter().find(|v| v.id() == small).unwrap().paths).unwrap();
    assert!((bb.0[0] - 8.0).abs() < 1e-9, "sits just outside the right edge");
}

#[test]
fn spacing_evens_out_the_middle_shape() {
    let mut a = app();
    add(&mut a, vec![Path::closed(rect([1.0, 5.0], 1.0, 1.0, 0.0))]);
    let middle = add(&mut a, vec![Path::closed(rect([2.0, 5.0], 1.0, 1.0, 0.0))]);
    add(&mut a, vec![Path::closed(rect([9.0, 5.0], 1.0, 1.0, 0.0))]);
    a.space_selection(true);
    let bb = geom::bbox(&a.work.doc.vectors.iter().find(|v| v.id() == middle).unwrap().paths).unwrap();
    assert!(((bb.0[0] + bb.1[0]) / 2.0 - 5.0).abs() < 1e-9);
}

#[test]
fn join_reports_counts_and_respects_tolerance() {
    let mut a = app();
    add(&mut a, vec![Path::open(vec![[0.0, 0.0], [1.0, 0.0]])]);
    add(&mut a, vec![Path::open(vec![[1.05, 0.0], [2.0, 0.0]])]);
    assert_eq!(a.join_counts(0.01), ([0, 2], [0, 2]));
    assert_eq!(a.join_counts(0.1), ([0, 2], [0, 1]));
    a.join_with(0.1);
    assert_eq!(a.work.doc.vectors.len(), 1);
}

#[test]
fn array_and_circular_copies_with_grouping_and_angles() {
    let mut a = app();
    add(&mut a, vec![Path::closed(circle([1.0, 1.0], 0.5))]);
    let mut f = XformForm::new(Xform::BlockCopy, &a.work.doc.job);
    (f.rows, f.cols, f.group) = (2, 2, true);
    a.drawing.in_hand.form = LeftForm::Xform(f);
    a.apply_xform();
    assert_eq!(a.work.doc.vectors.len(), 1, "the shape and its copies are in one group");
    assert_eq!(a.work.doc.vectors[0].members.len(), 4);
    assert_eq!(a.work.selection.shapes, [a.work.doc.vectors[0].id()]);
    let undo = a.work.undo.len();
    a.ungroup_selected();
    assert_eq!(a.work.undo.len(), undo + 1);
    assert_eq!(a.work.doc.vectors.len(), 4);

    let mut b = app();
    add(&mut b, vec![Path::closed(circle([8.0, 5.0], 0.5))]);
    let mut f = XformForm::new(Xform::CircularCopy, &b.work.doc.job);
    (f.count, f.dx, f.dy, f.total_angle, f.angle) = (3, 5.0, 5.0, false, 90.0);
    b.drawing.in_hand.form = LeftForm::Xform(f);
    b.apply_xform();
    let (lo, _) = geom::bbox(&b.work.doc.vectors[1].paths).unwrap();
    assert!((lo[1] - 1.5).abs() < 0.01, "the first copy is a quarter turn clockwise, {lo:?}");
}

#[test]
fn a_copied_circle_is_still_a_circle_unless_it_was_changed() {
    let mut a = app();
    let c = [1.0, 1.0];
    let id = a.work.doc.add_vector(vec![Path::closed(circle(c, 0.5))], Prim::Circle { c, r: 0.5 });
    a.work.selection.shapes = vec![id];
    let mut f = XformForm::new(Xform::BlockCopy, &a.work.doc.job);
    (f.rows, f.cols, f.use_offset, f.dx, f.dy) = (1, 2, true, 3.0, 0.0);
    a.drawing.in_hand.form = LeftForm::Xform(f);
    a.apply_xform();
    assert_eq!(a.work.doc.vectors.len(), 2);
    let Prim::Circle { c, r } = a.work.doc.vectors[1].prim() else { panic!("{:?}", a.work.doc.vectors[1].prim()) };
    assert!((c[0] - 4.0).abs() < 1e-9 && (c[1] - 1.0).abs() < 1e-9 && (r - 0.5).abs() < 1e-9, "{c:?} {r}");
}

#[test]
fn copy_along_places_circles_and_objects_on_the_curve() {
    let mut a = app();
    add(&mut a, vec![Path::open(vec![[0.0, 0.0], [10.0, 0.0]])]);
    let mut f = XformForm::new(Xform::CopyAlong, &a.work.doc.job);
    (f.copy_circles, f.by_number, f.count, f.size) = (true, true, 3, 0.2);
    a.drawing.in_hand.form = LeftForm::Xform(f);
    a.apply_xform();
    assert_eq!(a.work.doc.vectors.len(), 4);
    let centres: Vec<f64> = a.work.doc.vectors[1..]
        .iter()
        .map(|v| {
            let (lo, hi) = geom::bbox(&v.paths).unwrap();
            (lo[0] + hi[0]) / 2.0
        })
        .collect();
    assert!((centres[0]).abs() < 1e-6 && (centres[1] - 5.0).abs() < 1e-6 && (centres[2] - 10.0).abs() < 1e-6, "{centres:?}");
}

#[test]
fn fillet_rounds_a_rectangle_corner_to_the_right_size() {
    let mut a = app();
    add(&mut a, vec![Path::closed(rect([5.0, 5.0], 4.0, 4.0, 0.0))]);
    assert!(a.fillet_at([3.0, 3.0], 0.1, 0.5, FilletKind::Normal));
    let path = &a.work.doc.vectors[0].paths[0];
    assert!(path.pts.len() > 10);
    assert!(!path.pts.iter().any(|p| p[0] == 3.0 && p[1] == 3.0), "the sharp corner is gone");
    let mid = path.pts[12];
    let d = (mid[0] - 3.5).hypot(mid[1] - 3.5);
    assert!((d - 0.5).abs() < 1e-6, "on the arc: {d}");
    assert!(geom::signed_area(&path.pts) < 16.0);
    assert!(!a.fillet_at([9.0, 9.0], 0.1, 0.5, FilletKind::Normal), "nothing to round there");
}

/// The person's report: a corner where two curves meet (many short pieces each side) is rounded
/// too, with the click caught on the corner rather than on a point of a curve.
#[test]
fn fillet_rounds_a_corner_between_two_curves() {
    let mut a = app();
    // A lens: two arcs of radius 10 meeting at two sharp corners, (±8.66, 0).
    let mut pts: Vec<P> = Vec::new();
    for k in 0..=60 {
        let t = (150.0 - 120.0 * k as f64 / 60.0f64).to_radians();
        pts.push([10.0 * t.cos(), -5.0 + 10.0 * t.sin()]);
    }
    for k in 1..60 {
        let t = (-30.0 - 120.0 * k as f64 / 60.0f64).to_radians();
        pts.push([10.0 * t.cos(), 5.0 + 10.0 * t.sin()]);
    }
    add(&mut a, vec![Path::closed(pts)]);
    let cusp = [10.0 * 30f64.to_radians().cos(), 0.0];
    // Clicked a little off the corner, nearer the curve's own points.
    let click = [cusp[0] - 0.3, 0.2];
    let plan = FilletPlan::at(&a.work.doc.vectors, a.work.doc.sight(), click, 0.5, 1.0, FilletKind::Normal);
    let (start, end) = plan.map(|p| (p.start, p.end)).expect("a corner to round");
    assert!(a.fillet_at(click, 0.5, 1.0, FilletKind::Normal), "{}", a.work.notices.status);
    let path = &a.work.doc.vectors[0].paths[0];
    assert!(path.closed);
    let nearest = path.pts.iter().map(|p| (p[0] - cusp[0]).hypot(p[1] - cusp[1])).fold(f64::MAX, f64::min);
    // A 120° corner: the arc's centre is r / sin 60° from the point, so the arc passes
    // 1.155 - 1 = 0.155 from it (a little more, as the sides bulge).
    assert!(nearest > 0.15 && nearest < 0.25, "the sharp point is gone: {nearest}");
    // The arc meets each curve: its ends lie on the two circles.
    let on = |p: P, cy: f64| ((p[0]).hypot(p[1] - cy) - 10.0).abs() < 0.05;
    assert!((on(start, -5.0) || on(start, 5.0)) && (on(end, -5.0) || on(end, 5.0)), "{start:?} {end:?}");
    // The other corner is still sharp.
    assert!(path.pts.iter().any(|p| (p[0] + cusp[0]).abs() < 1e-6 && p[1].abs() < 1e-6));
}

#[test]
fn join_takes_the_nearest_end_and_closes_with_small_gaps() {
    // A square drawn as four lines with small gaps, and a stray line whose end is near a corner
    // but farther than the square's own next side.
    let sides = vec![
        Path::open(vec![[0.0, 0.0], [10.0, 0.0]]),
        Path::open(vec![[10.03, 0.02], [10.0, 10.0]]),
        Path::open(vec![[10.0, 10.04], [0.0, 10.0]]),
        Path::open(vec![[0.0, 9.97], [0.01, 0.03]]),
        Path::open(vec![[10.08, 0.0], [20.0, 0.0]]),
    ];
    let joined = join_paths(sides, 0.1);
    let closed: Vec<&Path> = joined.iter().filter(|p| p.closed).collect();
    assert_eq!(closed.len(), 1, "{joined:?}");
    assert_eq!(closed[0].pts.len(), 4, "one point per corner: {:?}", closed[0].pts);
    assert!((geom::signed_area(&closed[0].pts).abs() - 100.0).abs() < 1.0);
    assert_eq!(joined.iter().filter(|p| !p.closed).count(), 1, "the stray line stays apart");
}

/// As the person showed, radius 4 on a square corner: the dog-bone's circle
/// goes through the corner and the outline follows it; the T-bone is a half circle on the second
/// side; the plasma loop runs both sides past the corner round a circle outside.
#[test]
fn dog_bone_t_bone_and_loop_follow_the_outline() {
    let (a, c, b) = ([0.0, 10.0], [0.0, 0.0], [10.0, 0.0]);
    let near = |p: P, q: P| (p[0] - q[0]).hypot(p[1] - q[1]) < 1e-6;
    let d = 4.0 * 2f64.sqrt();
    let dog = corner_points(a, c, b, 4.0, FilletKind::DogBone, false).unwrap();
    assert!(near(dog[0], [0.0, d]) && near(*dog.last().unwrap(), [d, 0.0]), "{:?} {:?}", dog[0], dog.last());
    let centre = [d / 2.0, d / 2.0];
    assert!(dog.iter().all(|p| ((p[0] - centre[0]).hypot(p[1] - centre[1]) - 4.0).abs() < 1e-6));
    assert!(dog.iter().any(|p| near(*p, c)), "through the corner");
    let t = corner_points(a, c, b, 4.0, FilletKind::TBone, false).unwrap();
    assert!(near(t[0], c) && near(*t.last().unwrap(), [8.0, 0.0]));
    let low = t.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
    assert!((low + 4.0).abs() < 1e-6, "below, away from the first side: {low}");
    // On the first side instead: from 8 up that side, round below... to the corner.
    let t1 = corner_points(a, c, b, 4.0, FilletKind::TBone, true).unwrap();
    assert!(near(t1[0], [0.0, 8.0]) && near(*t1.last().unwrap(), c), "{:?} {:?}", t1[0], t1.last());
    let left = t1.iter().map(|p| p[0]).fold(f64::MAX, f64::min);
    assert!((left + 4.0).abs() < 1e-6, "out to the left, away from the second side: {left}");
    let lp = corner_points(a, c, b, 4.0, FilletKind::Loop, false).unwrap();
    assert!(near(lp[0], c) && near(*lp.last().unwrap(), c));
    assert!(near(lp[1], [0.0, -4.0]) && near(lp[lp.len() - 2], [-4.0, 0.0]), "{:?} {:?}", lp[1], lp[lp.len() - 2]);
    let far = lp.iter().map(|p| p[0] + p[1]).fold(f64::MAX, f64::min);
    assert!((far - (-8.0 - 4.0 * 2f64.sqrt())).abs() < 0.1, "round the far side: {far}");
}

/// The person's request: on a corner, the T-bone goes along the side clicked nearer to.
#[test]
fn t_bone_goes_along_the_side_clicked() {
    for (click, along_x) in [([3.4, 3.05], true), ([3.05, 3.4], false)] {
        let mut a = app();
        add(&mut a, vec![Path::closed(rect([5.0, 5.0], 4.0, 4.0, 0.0))]);
        assert!(a.fillet_at(click, 0.6, 0.25, FilletKind::TBone), "{}", a.work.notices.status);
        let (lo, hi) = geom::bbox(&a.work.doc.vectors[0].paths).unwrap();
        // Along the bottom side it bulges below it; along the left side, out to the left.
        if along_x {
            assert!(lo[1] < 3.0 - 0.2 && (lo[0] - 3.0).abs() < 1e-6, "{lo:?} {hi:?}");
        } else {
            assert!(lo[0] < 3.0 - 0.2 && (lo[1] - 3.0).abs() < 1e-6, "{lo:?} {hi:?}");
        }
    }
}

#[test]
fn dog_bone_extends_past_the_corner() {
    let mut a = app();
    add(&mut a, vec![Path::closed(rect([5.0, 5.0], 4.0, 4.0, 0.0))]);
    assert!(a.fillet_at([3.0, 3.0], 0.1, 0.25, FilletKind::DogBone));
    let (lo, _) = geom::bbox(&a.work.doc.vectors[0].paths).unwrap();
    assert!(lo[0] < 3.0 && lo[1] < 3.0, "{lo:?}");
}

/// The person's report: the trim stopped where nothing could be seen. Lines on a hidden layer
/// (or another sheet) don't cut; a line that only touches another (a T) does.
#[test]
fn trim_stops_at_what_can_be_seen() {
    let mut a = app();
    add(&mut a, vec![Path::open(vec![[0.0, 5.0], [10.0, 5.0]])]);
    add(&mut a, vec![Path::open(vec![[3.0, 0.0], [3.0, 10.0]])]);
    let hidden = add(&mut a, vec![Path::open(vec![[7.0, 0.0], [7.0, 10.0]])]);
    a.work.doc.layers.push(crate::project::Layer::named("hidden"));
    a.work.doc.layers[1].visible = false;
    a.work.doc.vectors.iter_mut().find(|v| v.id() == hidden).unwrap().layer = 1;
    // A T: a line whose end sits on the first one.
    add(&mut a, vec![Path::open(vec![[1.5, 10.0], [1.5, 5.0]])]);
    a.work.selection.shapes.clear();
    assert!(a.trim_at([8.0, 5.0], 0.2, false));
    let first = &a.work.doc.vectors[0];
    let right = first.paths.iter().flat_map(|p| p.pts.iter().map(|q| q[0])).fold(0.0, f64::max);
    assert!((right - 3.0).abs() < 1e-9, "cut at the visible crossing, not the hidden line: {right}");
    assert!(a.trim_at([0.5, 5.0], 0.2, false));
    let left = a.work.doc.vectors[0].paths.iter().flat_map(|p| p.pts.iter().map(|q| q[0])).fold(f64::MAX, f64::min);
    assert!((left - 1.5).abs() < 1e-9, "cut where the T touches it: {left}");
}

#[test]
fn trim_removes_only_the_clicked_stretch() {
    let mut a = app();
    add(&mut a, vec![Path::open(vec![[0.0, 5.0], [10.0, 5.0]])]);
    add(&mut a, vec![Path::open(vec![[3.0, 0.0], [3.0, 10.0]])]);
    add(&mut a, vec![Path::open(vec![[7.0, 0.0], [7.0, 10.0]])]);
    assert!(a.trim_at([5.0, 5.0], 0.1, false));
    let line = &a.work.doc.vectors[0];
    assert_eq!(line.paths.len(), 2, "split into two pieces");
    assert!((line.paths[0].pts.last().unwrap()[0] - 3.0).abs() < 1e-9);
    assert!((line.paths[1].pts[0][0] - 7.0).abs() < 1e-9);
    assert!(!a.trim_at([0.5, 9.0], 0.1, false), "nothing there");
}

#[test]
fn trim_on_a_closed_shape_keeps_the_rest_open() {
    let mut a = app();
    add(&mut a, vec![Path::closed(rect([5.0, 5.0], 4.0, 4.0, 0.0))]);
    add(&mut a, vec![Path::open(vec![[5.0, 0.0], [5.0, 10.0]])]);
    assert!(a.trim_at([4.0, 3.0], 0.1, false));
    let piece = &a.work.doc.vectors[0].paths[0];
    assert!(!piece.closed);
    assert!(piece.pts.iter().any(|p| p[0] == 7.0 && p[1] == 7.0), "the far side stays");
    let shift_del = a.trim_at([5.0, 9.5], 0.1, true);
    assert!(shift_del);
    assert_eq!(a.work.doc.vectors.len(), 1);
}

#[test]
fn validator_finds_and_fixes_problems() {
    let mut a = app();
    add(&mut a, vec![Path::open(vec![[0.0, 0.0], [1.0, 0.0], [1.0, 0.0], [2.0, 0.0]])]);
    add(&mut a, vec![Path::open(vec![[1.5, -1.0], [1.5, 1.0]])]);
    add(&mut a, vec![Path::open(vec![[5.0, 5.0], [6.0, 5.0]])]);
    add(&mut a, vec![Path::open(vec![[6.0, 5.0], [5.0, 5.0]])]);
    a.work.selection.shapes.clear();
    a.validate();
    let count = |k| a.drawing.check.found().iter().filter(|i| i.kind == k).count();
    assert_eq!(count(IssueKind::ZeroLength), 1);
    assert_eq!(count(IssueKind::Overlap), 1);
    assert_eq!(count(IssueKind::Intersection), 1);
    a.fix_zero_length();
    assert_eq!(a.work.doc.vectors[0].paths[0].pts.len(), 3);
}

#[test]
fn dimension_measures_and_goes_on_its_own_layer() {
    let mut a = app();
    let f = XformForm::new(Xform::Dimension, &a.work.doc.job);
    a.add_dimension([1.0, 1.0], [4.0, 5.0], DimKind::Horizontal, &f);
    assert_eq!(a.work.doc.layers.last().unwrap().name, "Dimensions");
    let (lo, hi) = geom::bbox(a.work.doc.vectors[0].paths[..3].iter()).unwrap();
    assert!((hi[0] - lo[0] - 3.0).abs() < 1e-9, "spans the horizontal distance");
}

#[test]
fn nesting_keeps_parts_apart_and_on_the_sheet() {
    let mut a = app();
    for _ in 0..4 {
        add(&mut a, vec![Path::closed(rect([5.0, 5.0], 3.0, 2.0, 0.0))]);
    }
    let mut f = XformForm::new(Xform::Nest, &a.work.doc.job);
    (f.tool_dia, f.clearance, f.border) = (0.25, 0.0, 0.5);
    a.drawing.in_hand.form = LeftForm::Xform(f);
    a.apply_xform();
    let boxes: Vec<(P, P)> = a.work.doc.vectors.iter().map(|v| geom::bbox(&v.paths).unwrap()).collect();
    for b in &boxes {
        assert!(b.0[0] >= 0.5 - 1e-9 && b.1[0] <= 9.5 + 1e-9 && b.0[1] >= 0.5 - 1e-9, "{b:?}");
    }
    for i in 0..boxes.len() {
        for j in i + 1..boxes.len() {
            let (p, q) = (boxes[i], boxes[j]);
            let apart = p.1[0] + 0.24 < q.0[0] || q.1[0] + 0.24 < p.0[0] || p.1[1] + 0.24 < q.0[1] || q.1[1] + 0.24 < p.0[1];
            assert!(apart, "{p:?} {q:?}");
        }
    }
}

#[test]
fn text_follows_the_curve() {
    let mut a = app();
    let prim = Prim::Text { at: [0.0, 0.0], height: 0.5, text: "AB".into(), style: Default::default() };
    let t = a.work.doc.add_vector(prim.paths(), prim);
    let c = a.work.doc.add_vector(vec![Path::open(vec![[0.0, 3.0], [10.0, 3.0]])], Prim::Free);
    a.work.selection.shapes = vec![t, c];
    let mut f = XformForm::new(Xform::TextOnCurve, &a.work.doc.job);
    f.anchor = Datum::Centre;
    f.distance = 0.0;
    a.drawing.in_hand.form = LeftForm::Xform(f);
    a.apply_xform();
    let (lo, hi) = geom::bbox(&a.work.doc.vectors[0].paths).unwrap();
    assert!(lo[1] > 2.9 && hi[1] < 3.6, "{lo:?} {hi:?}");
    assert!((lo[0] + hi[0]) / 2.0 > 4.0 && (lo[0] + hi[0]) / 2.0 < 6.0, "centred on the curve");
}

#[test]
fn set_size_and_rotate_can_treat_each_shape_on_its_own() {
    let mut a = app();
    let one = add(&mut a, vec![Path::closed(rect([2.0, 2.0], 1.0, 1.0, 0.0))]);
    let two = add(&mut a, vec![Path::closed(rect([8.0, 8.0], 1.0, 1.0, 0.0))]);
    let mut f = XformForm::new(Xform::Scale, &a.work.doc.job);
    (f.sx, f.each) = (200.0, true);
    a.drawing.in_hand.form = LeftForm::Xform(f);
    a.apply_xform();
    for (id, c) in [(one, 2.0), (two, 8.0)] {
        let (lo, hi) = geom::bbox(&a.work.doc.vectors.iter().find(|v| v.id() == id).unwrap().paths).unwrap();
        assert!((hi[0] - lo[0] - 2.0).abs() < 1e-9, "doubled");
        assert!(((lo[0] + hi[0]) / 2.0 - c).abs() < 1e-9, "stays centred on itself");
    }
    let mut f = XformForm::new(Xform::Rotate, &a.work.doc.job);
    (f.angle, f.each) = (45.0, true);
    a.drawing.in_hand.form = LeftForm::Xform(f);
    a.apply_xform();
    let (lo, hi) = geom::bbox(&a.work.doc.vectors.iter().find(|v| v.id() == two).unwrap().paths).unwrap();
    assert!(((lo[0] + hi[0]) / 2.0 - 8.0).abs() < 1e-9, "turned about its own centre");
}

#[test]
fn a_side_length_gives_the_radius_and_back() {
    // A hexagon's side is its radius; a square's is the radius times the square root of two.
    assert!((DrawForm::side_of(2.0, 6) - 2.0).abs() < 1e-9);
    assert!((DrawForm::radius_for_side(2.0, 6) - 2.0).abs() < 1e-9);
    assert!((DrawForm::side_of(1.0, 4) - 2f64.sqrt()).abs() < 1e-9);
    for sides in [3, 5, 8, 12] {
        let r = DrawForm::radius_for_side(3.0, sides);
        let pts = geom::polygon([0.0, 0.0], r, sides);
        let d = ((pts[0][0] - pts[1][0]).powi(2) + (pts[0][1] - pts[1][1]).powi(2)).sqrt();
        assert!((d - 3.0).abs() < 1e-9, "{sides} sides: {d}");
    }
}

#[test]
fn the_edit_key_opens_the_tool_the_shape_was_drawn_with() {
    let mut a = app();
    let star = Prim::Star { c: [3.0, 3.0], outer: 2.0, inner: 1.0, points: 5 };
    let id = a.work.doc.add_vector(star.paths(), star);
    a.work.selection.shapes = vec![id];
    assert!(a.edit_selected_shape());
    let LeftForm::Draw(f) = &a.drawing.in_hand.form else { panic!("no form") };
    assert_eq!((f.kind, f.editing, f.sides), (DrawKind::Star, Some(id), 5));
}

#[test]
fn the_edit_key_knows_an_imported_circle() {
    let mut a = app();
    let id = a.work.doc.add_vector(vec![geom::Path::closed(geom::circle([4.0, 4.0], 1.0))], Prim::Free);
    a.work.selection.shapes = vec![id];
    assert!(a.edit_selected_shape());
    let LeftForm::Draw(f) = &a.drawing.in_hand.form else { panic!("no form") };
    assert_eq!((f.kind, f.editing), (DrawKind::Circle, Some(id)));
    assert!((f.r - 1.0).abs() < 1e-3);
}

#[test]
fn the_edit_key_leaves_a_free_line_alone() {
    let mut a = app();
    let id = a.work.doc.add_vector(vec![geom::Path::open(vec![[0.0, 0.0], [1.0, 2.0]])], Prim::Free);
    a.work.selection.shapes = vec![id];
    assert!(!a.edit_selected_shape());
    assert!(matches!(a.drawing.in_hand.form, LeftForm::None));
}
