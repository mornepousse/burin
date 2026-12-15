//! Each relation makes the drawing true to it, and keeps it so when things move.

use super::*;
use crate::project::{Datum, Doc, Prim};

#[test]
fn horizontal_and_vertical_straighten_a_line() {
    let mut a = app();
    let l = line(&mut a, [1.0, 1.0], [4.0, 2.0]);
    assert!(a.add_constraint(Kind::Horizontal, &[seg(l)]));
    let p = pts(&a, l);
    assert!((p[0][1] - p[1][1]).abs() < 1e-5, "{p:?}");
    let m = line(&mut a, [5.0, 1.0], [6.0, 4.0]);
    assert!(a.add_constraint(Kind::Vertical, &[seg(m)]));
    let p = pts(&a, m);
    assert!((p[0][0] - p[1][0]).abs() < 1e-5);
}

#[test]
fn coincident_joins_two_lines_and_they_stay_joined_when_dragged() {
    let mut a = app();
    let l1 = line(&mut a, [0.0, 0.0], [2.0, 0.0]);
    let l2 = line(&mut a, [3.0, 1.0], [5.0, 1.0]);
    assert!(a.add_constraint(Kind::Coincident, &[Elem::Node { v: l1, path: 0, node: 1 }, Elem::Node { v: l2, path: 0, node: 0 }]));
    let (p, q) = (pts(&a, l1)[1], pts(&a, l2)[0]);
    assert!((p[0] - q[0]).hypot(p[1] - q[1]) < 1e-4);
    // Move the second line: the first one's end comes along.
    a.work.selection.shapes = vec![l2];
    a.work.translate_selected(1.0, 2.0);
    a.maintain_constraints();
    let (p, q) = (pts(&a, l1)[1], pts(&a, l2)[0]);
    assert!((p[0] - q[0]).hypot(p[1] - q[1]) < 1e-4, "{p:?} {q:?}");
    assert!((q[0] - (2.5 + 1.0)).abs() < 1.0, "the moved line stays where it was put");
}

#[test]
fn concentric_holes_follow_each_other() {
    let mut a = app();
    let inner = disc(&mut a, [2.0, 2.0], 0.5);
    let outer = disc(&mut a, [3.0, 3.0], 1.0);
    assert!(a.add_constraint(Kind::Concentric, &[Elem::Round { v: inner }, Elem::Round { v: outer }]));
    a.work.selection.shapes = vec![outer];
    a.work.translate_selected(4.0, 1.0);
    a.maintain_constraints();
    let (c1, r1) = circle_of(&a, inner);
    let (c2, r2) = circle_of(&a, outer);
    assert!((c1[0] - c2[0]).hypot(c1[1] - c2[1]) < 1e-4, "{c1:?} {c2:?}");
    assert!((r1 - 0.5).abs() < 1e-3 && (r2 - 1.0).abs() < 1e-3, "sizes are untouched");
    assert!(matches!(a.work.doc.vectors[0].prim(), Prim::Circle { .. }), "still an editable circle");
}

#[test]
fn equal_circles_share_a_resize() {
    let mut a = app();
    let d1 = disc(&mut a, [2.0, 2.0], 0.5);
    let d2 = disc(&mut a, [5.0, 5.0], 0.5);
    assert!(a.add_constraint(Kind::Equal, &[Elem::Round { v: d1 }, Elem::Round { v: d2 }]));
    a.work.selection.shapes = vec![d1];
    a.resize_each(Some(2.0), None, None, Datum::Centre, false);
    a.maintain_constraints();
    assert!((circle_of(&a, d2).1 - 1.0).abs() < 1e-3, "{:?}", circle_of(&a, d2));
    assert!((circle_of(&a, d1).1 - 1.0).abs() < 1e-3);
}

#[test]
fn parallel_perpendicular_equal_length_and_angle() {
    let mut a = app();
    let l1 = line(&mut a, [0.0, 0.0], [4.0, 0.0]);
    let l2 = line(&mut a, [0.0, 2.0], [3.0, 3.0]);
    assert!(a.add_constraint(Kind::Parallel, &[seg(l1), seg(l2)]));
    let (p, q) = (pts(&a, l1), pts(&a, l2));
    let cross = (p[1][0] - p[0][0]) * (q[1][1] - q[0][1]) - (p[1][1] - p[0][1]) * (q[1][0] - q[0][0]);
    assert!(cross.abs() < 1e-3, "{cross}");

    let mut b = app();
    let l1 = line(&mut b, [0.0, 0.0], [4.0, 0.0]);
    let l2 = line(&mut b, [5.0, 0.0], [7.0, 1.0]);
    assert!(b.add_constraint(Kind::Perpendicular, &[seg(l1), seg(l2)]));
    let (p, q) = (pts(&b, l1), pts(&b, l2));
    let dot = (p[1][0] - p[0][0]) * (q[1][0] - q[0][0]) + (p[1][1] - p[0][1]) * (q[1][1] - q[0][1]);
    assert!(dot.abs() < 1e-3, "{dot}");
    assert!(b.add_constraint(Kind::Equal, &[seg(l1), seg(l2)]));
    let (p, q) = (pts(&b, l1), pts(&b, l2));
    assert!(((p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]) - (q[1][0] - q[0][0]).hypot(q[1][1] - q[0][1])).abs() < 1e-3);

    let mut c = app();
    let l1 = line(&mut c, [0.0, 0.0], [4.0, 0.0]);
    let l2 = line(&mut c, [0.0, 2.0], [2.0, 4.0]);
    assert!(c.add_constraint(Kind::Angle, &[seg(l1), seg(l2)]));
    assert!((c.work.doc.constraints[0].value - 45.0).abs() < 1e-6);
    c.work.doc.constraints[0].value = 30.0;
    c.maintain_constraints();
    let (p, q) = (pts(&c, l1), pts(&c, l2));
    let turn = ((q[1][1] - q[0][1]).atan2(q[1][0] - q[0][0]) - (p[1][1] - p[0][1]).atan2(p[1][0] - p[0][0])).to_degrees();
    assert!((turn - 30.0).abs() < 0.05, "{turn}");
}

#[test]
fn tangent_makes_a_line_touch_a_circle() {
    let mut a = app();
    let d = disc(&mut a, [5.0, 5.0], 1.0);
    let l = line(&mut a, [1.0, 8.0], [9.0, 8.0]);
    assert!(a.add_constraint(Kind::Tangent, &[seg(l), Elem::Round { v: d }]));
    let (c, r) = circle_of(&a, d);
    let p = pts(&a, l);
    let gap = geom::dist2_seg(c, p[0], p[1]).sqrt();
    assert!((gap - r).abs() < 1e-3, "{gap} vs {r}");

    let mut b = app();
    let d1 = disc(&mut b, [2.0, 5.0], 1.0);
    let d2 = disc(&mut b, [7.0, 5.0], 0.5);
    assert!(b.add_constraint(Kind::Tangent, &[Elem::Round { v: d1 }, Elem::Round { v: d2 }]));
    let (c1, c2) = (circle_of(&b, d1).0, circle_of(&b, d2).0);
    assert!(((c1[0] - c2[0]).hypot(c1[1] - c2[1]) - 1.5).abs() < 1e-3);
}

#[test]
fn midpoint_centres_a_point_on_a_line() {
    let mut a = app();
    let l = line(&mut a, [0.0, 0.0], [4.0, 0.0]);
    let d = disc(&mut a, [1.0, 3.0], 0.25);
    assert!(a.add_constraint(Kind::Midpoint, &[Elem::Centre { v: d }, seg(l)]));
    let (c, _) = circle_of(&a, d);
    let p = pts(&a, l);
    assert!((c[0] - (p[0][0] + p[1][0]) / 2.0).abs() < 1e-3 && (c[1] - (p[0][1] + p[1][1]) / 2.0).abs() < 1e-3);
}

#[test]
fn fixed_shapes_stay_put_and_others_adjust() {
    let mut a = app();
    let anchor = disc(&mut a, [2.0, 2.0], 0.5);
    let other = disc(&mut a, [6.0, 6.0], 0.5);
    assert!(a.add_constraint(Kind::Fixed, &[Elem::Centre { v: anchor }]));
    assert!(a.add_constraint(Kind::Concentric, &[Elem::Round { v: anchor }, Elem::Round { v: other }]));
    let (c, _) = circle_of(&a, anchor);
    assert!((c[0] - 2.0).abs() < 1e-6 && (c[1] - 2.0).abs() < 1e-6, "the fixed one didn't move");
    assert!((circle_of(&a, other).0[0] - 2.0).abs() < 1e-4);
    // Dragging the fixed shape away: it goes back.
    a.work.selection.shapes = vec![anchor];
    a.work.translate_selected(3.0, 0.0);
    a.maintain_constraints();
    assert!((circle_of(&a, anchor).0[0] - 2.0).abs() < 1e-4);
}

#[test]
fn a_rectangle_stays_square_when_tied_to_something() {
    let mut a = app();
    let r = a
        .work
        .doc
        .add_vector(vec![Path::closed(rect([5.0, 5.0], 4.0, 2.0, 0.0))], Prim::Rect { c: [5.0, 5.0], w: 4.0, h: 2.0, corner: 0.0 });
    let d = disc(&mut a, [1.0, 1.0], 0.5);
    assert!(a.add_constraint(Kind::Coincident, &[Elem::Node { v: r, path: 0, node: 0 }, Elem::Centre { v: d }]));
    let p = pts(&a, r);
    assert!((p[0][1] - p[1][1]).abs() < 1e-3 && (p[1][0] - p[2][0]).abs() < 1e-3, "{p:?}");
    assert!((p[2][1] - p[3][1]).abs() < 1e-3 && (p[3][0] - p[0][0]).abs() < 1e-3, "{p:?}");
}

#[test]
fn impossible_rules_are_refused_and_change_nothing() {
    let mut a = app();
    let d1 = disc(&mut a, [2.0, 2.0], 0.5);
    let d2 = disc(&mut a, [6.0, 2.0], 0.5);
    assert!(a.add_constraint(Kind::Fixed, &[Elem::Centre { v: d1 }]));
    assert!(a.add_constraint(Kind::Fixed, &[Elem::Centre { v: d2 }]));
    let count = a.work.doc.constraints.len();
    assert!(!a.add_constraint(Kind::Coincident, &[Elem::Centre { v: d1 }, Elem::Centre { v: d2 }]));
    assert_eq!(a.work.doc.constraints.len(), count);
    assert!((circle_of(&a, d2).0[0] - 6.0).abs() < 1e-6);
    assert!(a.work.notices.status.contains("can't hold"));
}

#[test]
fn a_conflict_from_a_value_change_is_flagged_without_damage() {
    let mut a = app();
    let d1 = disc(&mut a, [2.0, 2.0], 0.5);
    let d2 = disc(&mut a, [6.0, 2.0], 0.5);
    assert!(a.add_constraint(Kind::Fixed, &[Elem::Centre { v: d1 }]));
    assert!(a.add_constraint(Kind::Distance, &[Elem::Centre { v: d1 }, Elem::Centre { v: d2 }]));
    assert!(a.add_constraint(Kind::Fixed, &[Elem::Centre { v: d2 }]));
    a.work.doc.constraints[1].value = 9.0;
    a.maintain_constraints();
    assert!(a.drawing.rules.conflict);
    assert!((circle_of(&a, d2).0[0] - 6.0).abs() < 1e-6, "shapes stay as they were");
    a.work.doc.constraints[1].value = 4.0;
    a.maintain_constraints();
    assert!(!a.drawing.rules.conflict, "fixing the value clears the warning");
}

#[test]
fn deleting_a_shape_removes_its_rules_and_undo_brings_both_back() {
    let mut a = app();
    let d1 = disc(&mut a, [2.0, 2.0], 0.5);
    let d2 = disc(&mut a, [6.0, 2.0], 0.5);
    assert!(a.add_constraint(Kind::Equal, &[Elem::Round { v: d1 }, Elem::Round { v: d2 }]));
    a.work.selection.shapes = vec![d1];
    a.work.delete_selected();
    a.maintain_constraints();
    assert!(a.work.doc.constraints.is_empty());
    a.do_undo();
    a.maintain_constraints();
    assert_eq!(a.work.doc.constraints.len(), 1);
}

#[test]
fn rules_are_saved_with_the_project() {
    let mut a = app();
    let d1 = disc(&mut a, [2.0, 2.0], 0.5);
    let d2 = disc(&mut a, [6.0, 2.0], 0.5);
    assert!(a.add_constraint(Kind::Concentric, &[Elem::Round { v: d1 }, Elem::Round { v: d2 }]));
    let text = serde_json::to_string(&a.work.doc).unwrap();
    let back: Doc = serde_json::from_str(&text).unwrap();
    assert_eq!(back.constraints.len(), 1);
    assert_eq!(back.constraints[0].kind, Kind::Concentric);
    assert_eq!(back.constraints[0].items, a.work.doc.constraints[0].items);
}

#[test]
fn toolpaths_wait_for_recalculate_when_a_rule_moves_their_shapes() {
    let mut a = app();
    let d1 = disc(&mut a, [2.0, 5.0], 0.5);
    let d2 = disc(&mut a, [7.0, 5.0], 0.5);
    a.work.selection.shapes = vec![d2];
    a.start_op(crate::cam::toolpath::OpKind::Drill);
    a.calculate_op();
    a.work.selection.shapes = vec![d1];
    assert!(a.add_constraint(Kind::Fixed, &[Elem::Centre { v: d1 }]));
    assert!(a.add_constraint(Kind::Concentric, &[Elem::Round { v: d2 }, Elem::Round { v: d1 }]));
    a.maintain_constraints();
    let drilled = a.work.doc.toolpaths[0].moves().iter().find(|m| !m.rapid).unwrap().p;
    assert!((drilled[0] - 7.0).abs() < 1e-3, "not on its own: {drilled:?}");
    a.recalculate_all();
    let drilled = a.work.doc.toolpaths[0].moves().iter().find(|m| !m.rapid).unwrap().p;
    assert!((drilled[0] - 2.0).abs() < 1e-3, "the drill went with the hole: {drilled:?}");
}

#[test]
fn collinear_point_on_line_and_circle_and_symmetric() {
    let mut a = app();
    let l1 = line(&mut a, [0.0, 0.0], [3.0, 0.0]);
    let l2 = line(&mut a, [5.0, 1.0], [8.0, 1.5]);
    assert!(a.add_constraint(Kind::Collinear, &[seg(l1), seg(l2)]));
    let (p, q) = (pts(&a, l1), pts(&a, l2));
    assert!(geom_line_gap(p[0], p[1], q[0]) < 1e-3 && geom_line_gap(p[0], p[1], q[1]) < 1e-3);

    let mut b = app();
    let l = line(&mut b, [0.0, 5.0], [10.0, 5.0]);
    let d = disc(&mut b, [3.0, 8.0], 0.25);
    assert!(b.add_constraint(Kind::PointOnLine, &[Elem::Centre { v: d }, seg(l)]));
    let p = pts(&b, l);
    assert!(geom_line_gap(p[0], p[1], circle_of(&b, d).0) < 1e-3);

    let mut e = app();
    let big = disc(&mut e, [5.0, 5.0], 2.0);
    let dot = disc(&mut e, [9.0, 5.0], 0.1);
    assert!(e.add_constraint(Kind::PointOnCircle, &[Elem::Centre { v: dot }, Elem::Round { v: big }]));
    let (c1, r1) = circle_of(&e, big);
    let c2 = circle_of(&e, dot).0;
    assert!(((c1[0] - c2[0]).hypot(c1[1] - c2[1]) - r1).abs() < 1e-3);

    let mut g = app();
    let axis = line(&mut g, [5.0, 0.0], [5.0, 10.0]);
    let (d1, d2) = (disc(&mut g, [2.0, 3.0], 0.2), disc(&mut g, [7.0, 5.0], 0.2));
    assert!(g.add_constraint(Kind::Vertical, &[seg(axis)]));
    assert!(g.add_constraint(Kind::Symmetric, &[Elem::Centre { v: d1 }, Elem::Centre { v: d2 }, seg(axis)]));
    let (c1, c2) = (circle_of(&g, d1).0, circle_of(&g, d2).0);
    let x = pts(&g, axis)[0][0];
    assert!(((c1[0] + c2[0]) / 2.0 - x).abs() < 1e-3 && (c1[1] - c2[1]).abs() < 1e-3, "{c1:?} {c2:?} {x}");
}

#[test]
fn horizontal_and_vertical_also_work_on_two_points() {
    let mut a = app();
    let (d1, d2) = (disc(&mut a, [2.0, 3.0], 0.2), disc(&mut a, [7.0, 5.0], 0.2));
    assert!(a.add_constraint(Kind::Horizontal, &[Elem::Centre { v: d1 }, Elem::Centre { v: d2 }]));
    assert!((circle_of(&a, d1).0[1] - circle_of(&a, d2).0[1]).abs() < 1e-3);
}

#[test]
fn equal_takes_several_lines_at_once() {
    let mut a = app();
    let l = line(&mut a, [0.0, 0.0], [4.0, 0.0]);
    let m = line(&mut a, [0.0, 2.0], [3.0, 2.0]);
    let n = line(&mut a, [0.0, 4.0], [2.0, 4.0]);
    let items = Kind::Equal.arrange(&[seg(l), seg(m), seg(n)]).expect("three lines fit Equal");
    assert!(a.add_constraint(Kind::Equal, &items));
    assert_eq!(a.work.doc.constraints.iter().filter(|c| c.kind == Kind::Equal).count(), 2);
    a.maintain_constraints();
    let len = |a: &App, id| {
        let p = pts(a, id);
        (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1])
    };
    assert!((len(&a, m) - len(&a, l)).abs() < 1e-3 && (len(&a, n) - len(&a, l)).abs() < 1e-3);
    assert!(a.work.notices.status.contains('3'), "{}", a.work.notices.status);
}

#[test]
fn a_ruled_rectangle_turned_keeps_its_turn_and_its_shape() {
    let mut a = app();
    let r = a
        .work
        .doc
        .add_vector(vec![Path::closed(rect([5.0, 5.0], 6.0, 4.0, 0.0))], Prim::Rect { c: [5.0, 5.0], w: 6.0, h: 4.0, corner: 0.0 });
    assert!(a.make_dimension(&[Elem::Seg { v: r, path: 0, seg: 0 }], DimMode::Smart));
    a.drawing.rules.dim.edit = None;
    let rules_before = a.work.doc.constraints.len();
    a.work.selection.shapes = vec![r];
    let mut f = crate::ui::app::XformForm::new(crate::ui::app::Xform::Rotate, &a.work.doc.job);
    (f.angle, f.pivot) = (30.0, [5.0, 5.0]);
    a.drawing.in_hand.form = crate::ui::app::LeftForm::Xform(f);
    a.apply_xform();
    a.maintain_constraints();
    assert!(!a.drawing.rules.conflict, "the rules still agree");
    let p = pts(&a, r);
    let side = |i: usize| [p[(i + 1) % 4][0] - p[i][0], p[(i + 1) % 4][1] - p[i][1]];
    let turn = side(0)[1].atan2(side(0)[0]).to_degrees().rem_euclid(90.0);
    assert!((turn - 30.0).abs() < 1e-3, "still turned 30°: {turn}");
    let (u, v) = (side(0), side(1));
    assert!((u[0] * v[0] + u[1] * v[1]).abs() < 1e-6, "its corners are square");
    assert!(((u[0].hypot(u[1])) - 6.0).abs() < 1e-3, "its dimension still holds");
    // Its four level and upright sides became three relations to its first side, which say the same.
    assert_eq!(a.work.doc.constraints.len(), rules_before - 1, "{:?}", a.work.doc.constraints);
    assert!(a.work.doc.constraints.iter().all(|c| !matches!(c.kind, Kind::Horizontal | Kind::Vertical)));
}

#[test]
fn a_quarter_turn_swaps_level_and_upright() {
    let mut a = app();
    let l = line(&mut a, [2.0, 2.0], [6.0, 2.0]);
    assert!(a.add_constraint(Kind::Horizontal, &[seg(l)]));
    a.work.selection.shapes = vec![l];
    let mut f = crate::ui::app::XformForm::new(crate::ui::app::Xform::Rotate, &a.work.doc.job);
    (f.angle, f.pivot) = (90.0, [4.0, 2.0]);
    a.drawing.in_hand.form = crate::ui::app::LeftForm::Xform(f);
    a.apply_xform();
    a.maintain_constraints();
    assert_eq!(a.work.doc.constraints[0].kind, Kind::Vertical);
    let p = pts(&a, l);
    assert!((p[0][0] - p[1][0]).abs() < 1e-9 && (p[0][1] - p[1][1]).abs() > 3.9, "it stays upright: {p:?}");
}

#[test]
fn a_point_can_be_levelled_with_the_middle_of_a_line() {
    let mut a = app();
    let l = line(&mut a, [1.0, 1.0], [5.0, 3.0]);
    let d = disc(&mut a, [8.0, 6.0], 0.3);
    // Picked as by hand: a point, then a line.
    assert_eq!(Kind::Horizontal.want(&[Elem::Centre { v: d }]), Some(crate::project::constraints::Want::PointOrLine));
    let items = Kind::Horizontal.arrange(&[Elem::Centre { v: d }, seg(l)]).unwrap();
    assert!(a.add_constraint(Kind::Horizontal, &items));
    a.maintain_constraints();
    let p = pts(&a, l);
    let middle = (p[0][1] + p[1][1]) / 2.0;
    assert!((circle_of(&a, d).0[1] - middle).abs() < 1e-3, "{} against {middle}", circle_of(&a, d).0[1]);
    // Vertical: the point under the line's middle.
    let e = disc(&mut a, [9.0, 9.0], 0.3);
    assert!(a.add_constraint(Kind::Vertical, &[Elem::Centre { v: e }, seg(l)]));
    a.maintain_constraints();
    let p = pts(&a, l);
    assert!((circle_of(&a, e).0[0] - (p[0][0] + p[1][0]) / 2.0).abs() < 1e-3);
}
