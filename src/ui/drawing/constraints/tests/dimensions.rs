//! Dimensions: the right measure for what was clicked, and values changed later.

use super::*;

#[test]
fn distance_and_diameter_values_can_be_changed_later() {
    let mut a = app();
    let d1 = disc(&mut a, [2.0, 5.0], 0.5);
    let d2 = disc(&mut a, [6.0, 5.0], 0.5);
    assert!(a.add_constraint(Kind::Distance, &[Elem::Centre { v: d1 }, Elem::Centre { v: d2 }]));
    assert!((a.work.doc.constraints[0].value - 4.0).abs() < 1e-3);
    a.work.doc.constraints[0].value = 6.0;
    a.maintain_constraints();
    let (c1, c2) = (circle_of(&a, d1).0, circle_of(&a, d2).0);
    assert!(((c1[0] - c2[0]).hypot(c1[1] - c2[1]) - 6.0).abs() < 1e-3);
    assert!(a.add_constraint(Kind::Diameter, &[Elem::Round { v: d1 }]));
    let n = a.work.doc.constraints.len() - 1;
    a.work.doc.constraints[n].value = 2.0;
    a.maintain_constraints();
    assert!((circle_of(&a, d1).1 - 1.0).abs() < 1e-3);
}

#[test]
fn smart_dimension_picks_the_right_measure() {
    let mut a = app();
    let l = line(&mut a, [1.0, 1.0], [4.0, 5.0]);
    let m = line(&mut a, [6.0, 1.0], [9.0, 1.0]);
    let d = disc(&mut a, [5.0, 8.0], 1.0);
    let e = disc(&mut a, [8.0, 8.0], 0.5);
    // Line alone: its length.
    assert!(a.make_dimension(&[seg(l)], DimMode::Smart));
    assert_eq!(a.work.doc.constraints.last().unwrap().kind, Kind::Distance);
    assert!((a.work.doc.constraints.last().unwrap().value - 5.0).abs() < 1e-6);
    assert!(a.drawing.rules.dim.edit.is_some(), "the value box opens straight away");
    // Across only.
    assert!(a.make_dimension(&[seg(l)], DimMode::Horizontal));
    assert!((a.work.doc.constraints.last().unwrap().value - 3.0).abs() < 1e-6);
    // Circle alone: its diameter.
    assert!(a.make_dimension(&[Elem::Round { v: d }], DimMode::Smart));
    assert_eq!(a.work.doc.constraints.last().unwrap().kind, Kind::Diameter);
    // Two lines: the angle between them.
    assert!(a.make_dimension(&[seg(l), seg(m)], DimMode::Smart));
    assert_eq!(a.work.doc.constraints.last().unwrap().kind, Kind::Angle);
    // Two circles: centre to centre.
    assert!(a.make_dimension(&[Elem::Round { v: d }, Elem::Round { v: e }], DimMode::Smart));
    assert!((a.work.doc.constraints.last().unwrap().value - 3.0).abs() < 1e-6);
    // A point and a line: the square gap between them.
    assert!(a.make_dimension(&[Elem::Round { v: e }, seg(m)], DimMode::Smart));
    assert_eq!(a.work.doc.constraints.last().unwrap().kind, Kind::LineDistance);
    assert!((a.work.doc.constraints.last().unwrap().value - 7.0).abs() < 1e-6);
}

#[test]
fn typing_a_dimension_changes_the_drawing() {
    let mut a = app();
    let l = line(&mut a, [1.0, 2.0], [4.0, 2.0]);
    assert!(a.make_dimension(&[seg(l)], DimMode::Smart));
    assert!(a.set_dimension(0, 6.0));
    a.maintain_constraints();
    let p = pts(&a, l);
    assert!(((p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]) - 6.0).abs() < 1e-3);
    assert!(!a.set_dimension(0, -1.0), "negative sizes are refused");
    assert!(!a.set_dimension(0, 0.0));
}

#[test]
fn across_and_gap_dimensions_hold_after_a_change() {
    let mut a = app();
    let (d1, d2) = (disc(&mut a, [2.0, 3.0], 0.2), disc(&mut a, [7.0, 5.0], 0.2));
    assert!(a.make_dimension(&[Elem::Centre { v: d1 }, Elem::Centre { v: d2 }], DimMode::Vertical));
    assert!(a.set_dimension(0, 4.0));
    a.maintain_constraints();
    assert!(((circle_of(&a, d1).0[1] - circle_of(&a, d2).0[1]).abs() - 4.0).abs() < 1e-3);
    let l = line(&mut a, [0.0, 0.0], [10.0, 0.0]);
    assert!(a.make_dimension(&[Elem::Centre { v: d1 }, seg(l)], DimMode::Smart));
    let i = a.work.doc.constraints.len() - 1;
    assert!(a.set_dimension(i, 2.5));
    a.maintain_constraints();
    let p = pts(&a, l);
    assert!((geom_line_gap(p[0], p[1], circle_of(&a, d1).0) - 2.5).abs() < 1e-3);
}

/// The side of a rectangle that stands upright at its left or right.
fn upright_side(a: &App, id: u64, right: bool) -> Elem {
    let p = pts(a, id);
    let n = p.len();
    let pick = if right { f64::max } else { f64::min };
    let x = p.iter().map(|q| q[0]).fold(if right { f64::MIN } else { f64::MAX }, pick);
    let seg = (0..n).find(|&i| (p[i][0] - x).abs() < 1e-9 && (p[(i + 1) % n][0] - x).abs() < 1e-9).unwrap();
    Elem::Seg { v: id, path: 0, seg }
}

#[test]
fn across_and_up_dimensions_join_two_lines_of_two_shapes() {
    let mut a = app();
    let square = |a: &mut App, c: P| a.work.doc.add_vector(vec![Path::closed(rect(c, 4.0, 4.0, 0.0))], Prim::Free);
    let (s1, s2) = (square(&mut a, [3.0, 3.0]), square(&mut a, [12.0, 5.0]));
    let (right, left) = (upright_side(&a, s1, true), upright_side(&a, s2, false));
    // Across between a side of each: the gap between the squares, not an angle.
    assert!(a.make_dimension(&[right, left], DimMode::Horizontal));
    let c = a.work.doc.constraints.last().unwrap();
    assert_eq!(c.kind, Kind::DistanceX);
    assert!((c.value - 5.0).abs() < 1e-6, "{}", c.value);
    let i = a.work.doc.constraints.len() - 1;
    assert!(a.set_dimension(i, 8.0));
    a.maintain_constraints();
    // Each side moved whole: still upright, and 8 apart.
    let side_x = |a: &App, e: Elem| {
        let (p, q) = e.line_in(&a.work.doc).unwrap();
        assert!((p[0] - q[0]).abs() < 1e-3, "the side stays upright");
        p[0]
    };
    assert!(((side_x(&a, left) - side_x(&a, right)).abs() - 8.0).abs() < 1e-3);
    // Up between a line and a point works too; the smart mode keeps the angle for two lines.
    assert!(a.make_dimension(&[right, Elem::Node { v: s2, path: 0, node: 0 }], DimMode::Vertical));
    assert_eq!(a.work.doc.constraints.last().unwrap().kind, Kind::DistanceY);
    assert!(Kind::DistanceX.arrange(&[right, left]).is_some(), "the Across tile takes two lines too");
}

#[test]
fn a_dimension_the_rules_already_set_becomes_a_reference() {
    let mut a = app();
    let l = line(&mut a, [1.0, 2.0], [5.0, 2.0]);
    assert!(a.add_constraint(Kind::Fixed, &[Elem::Node { v: l, path: 0, node: 0 }]));
    assert!(a.add_constraint(Kind::Fixed, &[Elem::Node { v: l, path: 0, node: 1 }]));
    // Both ends are held: its length is a reference, not a refusal, and no value box opens.
    assert!(a.make_dimension(&[seg(l)], DimMode::Smart));
    let c = a.work.doc.constraints.last().unwrap().clone();
    assert!(c.driven);
    assert!((c.value - 4.0).abs() < 1e-6);
    assert!(a.drawing.rules.dim.edit.is_none());
    assert!(a.work.notices.status.contains("Fixed"), "it says which rules set it: {}", a.work.notices.status);
    let i = a.work.doc.constraints.len() - 1;
    assert!(!a.set_dimension(i, 6.0), "a reference can't be typed");
    // Without the second fixed end, the line can be stretched: the reference follows, holding nothing.
    a.work.doc.constraints.remove(1);
    let Some(v) = a.work.doc.vectors.iter_mut().find(|v| v.id() == l) else { panic!("the line") };
    v.paths[0].pts[1] = [8.0, 2.0];
    a.maintain_constraints();
    let reference = a.work.doc.constraints.iter().find(|c| c.driven).unwrap();
    assert!((reference.value - 7.0).abs() < 1e-6, "{}", reference.value);
    // It is still saved and read back as a reference.
    let text = serde_json::to_string(&a.work.doc.constraints).unwrap();
    let back: Vec<crate::project::constraints::Constraint> = serde_json::from_str(&text).unwrap();
    assert!(back.iter().any(|c| c.driven));
}

#[test]
fn a_relation_the_rules_already_make_says_which() {
    let mut a = app();
    let l = line(&mut a, [1.0, 2.0], [5.0, 2.0]);
    assert!(a.add_constraint(Kind::Horizontal, &[seg(l)]));
    let m = line(&mut a, [1.0, 4.0], [5.0, 4.0]);
    assert!(a.add_constraint(Kind::Horizontal, &[seg(m)]));
    assert!(!a.add_constraint(Kind::Parallel, &[seg(l), seg(m)]));
    assert!(a.work.notices.status.contains("Horizontal"), "{}", a.work.notices.status);
}

#[test]
fn a_distance_can_meet_a_circle_at_its_near_or_far_edge() {
    let mut a = app();
    let (d1, d2) = (disc(&mut a, [2.0, 5.0], 1.0), disc(&mut a, [12.0, 5.0], 2.0));
    // Clicked inside, the circles give their centres: 10 apart.
    assert!(a.make_dimension(&[Elem::Round { v: d1 }, Elem::Round { v: d2 }], DimMode::Smart));
    a.drawing.rules.dim.edit = None;
    assert!((a.work.doc.constraints[0].value - 10.0).abs() < 1e-6);
    let i = a.work.doc.constraints.len() - 1;
    assert!(a.work.doc.constraints[i].meets_a_circle(&a.work.doc, 0));
    // Near edges: the gap between them, nothing moved.
    a.set_edge(i, 0, Edge::Near);
    a.set_edge(i, 1, Edge::Near);
    assert!((a.work.doc.constraints[i].value - 7.0).abs() < 1e-3, "{}", a.work.doc.constraints[i].value);
    let (p, q) = a.work.doc.constraints[i].ends(&a.work.doc).unwrap();
    assert!(((q[0] - p[0]).hypot(q[1] - p[1]) - 7.0).abs() < 1e-3, "drawn between the edges: {p:?} {q:?}");
    // A gap of 9 moves the centres 12 apart.
    assert!(a.set_dimension(i, 9.0));
    a.maintain_constraints();
    let (c1, c2) = (circle_of(&a, d1).0, circle_of(&a, d2).0);
    assert!(((c2[0] - c1[0]).hypot(c2[1] - c1[1]) - 12.0).abs() < 1e-3);
    // The far edge of the second: the gap plus its diameter.
    a.set_edge(i, 1, Edge::Far);
    assert!((a.work.doc.constraints[i].value - 13.0).abs() < 1e-3, "{}", a.work.doc.constraints[i].value);
    // It is kept in the project.
    let text = serde_json::to_string(&a.work.doc.constraints[i]).unwrap();
    assert!(text.contains("Far"), "{text}");
}

#[test]
fn the_first_size_of_an_imported_drawing_scales_it_whole() {
    let mut a = app();
    // Two free shapes held together by a rule, as an imported drawing with rules added: no size yet.
    let l = line(&mut a, [0.0, 0.0], [2.0, 0.0]);
    let m = line(&mut a, [0.0, 1.0], [2.0, 1.0]);
    assert!(a.add_constraint(Kind::Parallel, &[seg(l), seg(m)]));
    assert!(a.make_dimension(&[seg(l)], DimMode::Smart));
    assert!(a.drawing.rules.dim.edit.is_some());
    let i = a.work.doc.constraints.len() - 1;
    assert!(a.set_dimension(i, 4.0));
    a.maintain_constraints();
    let len = |a: &App, id| {
        let p = pts(a, id);
        (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1])
    };
    assert!((len(&a, l) - 4.0).abs() < 1e-6 && (len(&a, m) - 4.0).abs() < 1e-6, "both scaled by 2");
    let gap = pts(&a, m)[0][1] - pts(&a, l)[0][1];
    assert!((gap - 2.0).abs() < 1e-6, "the gap too: {gap}");
    // Now it has a size: the next dimension stretches only what it measures.
    assert!(a.make_dimension(&[seg(m)], DimMode::Smart));
    let j = a.work.doc.constraints.len() - 1;
    assert!(a.set_dimension(j, 6.0));
    a.maintain_constraints();
    assert!((len(&a, l) - 4.0).abs() < 1e-3 && (len(&a, m) - 6.0).abs() < 1e-3);
}

#[test]
fn a_first_size_can_stretch_only_what_it_measures() {
    let mut a = app();
    let l = line(&mut a, [0.0, 0.0], [2.0, 0.0]);
    let m = line(&mut a, [0.0, 1.0], [2.0, 1.0]);
    assert!(a.add_constraint(Kind::Parallel, &[seg(l), seg(m)]));
    assert!(a.make_dimension(&[seg(l)], DimMode::Smart));
    a.drawing.rules.dim.stretch_only = true;
    let i = a.work.doc.constraints.len() - 1;
    assert!(a.set_dimension(i, 4.0));
    a.maintain_constraints();
    let p = pts(&a, m);
    assert!(((p[1][0] - p[0][0]) - 2.0).abs() < 1e-6, "the other line kept its length");
}

#[test]
fn where_its_text_goes_says_which_way_a_distance_measures() {
    use crate::project::constraints::{kind_for_label, turn_distance_to_label};
    let (a, b) = ([0.0, 0.0], [4.0, 3.0]);
    assert_eq!(kind_for_label(a, b, [2.0, 5.0]), Kind::DistanceX, "above: across");
    assert_eq!(kind_for_label(a, b, [2.0, -1.0]), Kind::DistanceX, "below: across");
    assert_eq!(kind_for_label(a, b, [6.0, 1.5]), Kind::DistanceY, "beside: up and down");
    assert_eq!(kind_for_label(a, b, [2.0, 1.5]), Kind::Distance, "between: straight");
    assert_eq!(kind_for_label(a, b, [6.0, 6.0]), Kind::Distance, "past a corner: straight");
    assert_eq!(kind_for_label(a, [4.0, 0.0], [2.0, 5.0]), Kind::Distance, "level points measure straight");
    let mut app = app();
    let (d1, d2) = (disc(&mut app, [2.0, 2.0], 0.2), disc(&mut app, [6.0, 5.0], 0.2));
    assert!(app.make_dimension(&[Elem::Centre { v: d1 }, Elem::Centre { v: d2 }], DimMode::Smart));
    assert!(turn_distance_to_label(&mut app.work.doc, 0, [4.0, 8.0]));
    let c = &app.work.doc.constraints[0];
    assert_eq!(c.kind, Kind::DistanceX);
    assert!((c.value - 4.0).abs() < 1e-6, "read again from the drawing: {}", c.value);
    assert!(!turn_distance_to_label(&mut app.work.doc, 0, [4.0, 9.0]), "already across");
}

#[test]
fn a_shape_can_be_placed_from_the_sheet_edge_and_corner() {
    use crate::project::constraints::{element_at, Want};
    let mut a = app();
    let d = disc(&mut a, [3.0, 4.0], 0.5);
    // A click on the sheet's left side, away from any shape, takes that side.
    let h = a.work.doc.job.height();
    let left = element_at(&a.work.doc, [0.05, h * 0.8], 0.5, Want::PointOrLine).unwrap();
    assert_eq!(left, Elem::SheetEdge { side: 3 });
    assert_eq!(element_at(&a.work.doc, [0.1, 0.05], 0.5, Want::Point).unwrap(), Elem::SheetCorner { corner: 0 });
    // From the left side: the circle moves to 20 from it, the sheet stays.
    assert!(a.make_dimension(&[Elem::Centre { v: d }, left], DimMode::Smart));
    let i = a.work.doc.constraints.len() - 1;
    assert!((a.work.doc.constraints[i].value - 3.0).abs() < 1e-6);
    assert!(a.set_dimension(i, 2.0));
    a.maintain_constraints();
    let c = circle_of(&a, d).0;
    assert!((c[0] - 2.0).abs() < 1e-3 && (c[1] - 4.0).abs() < 1e-3, "{c:?}");
    // Up from the bottom left corner, picked first: still the circle that moves.
    assert!(a.make_dimension(&[Elem::SheetCorner { corner: 0 }, Elem::Centre { v: d }], DimMode::Vertical));
    let j = a.work.doc.constraints.len() - 1;
    assert!(a.set_dimension(j, 1.5));
    a.maintain_constraints();
    let c = circle_of(&a, d).0;
    assert!((c[0] - 2.0).abs() < 1e-3 && (c[1] - 1.5).abs() < 1e-3, "{c:?}");
    // It names the sheet, and the first size scaling leaves it alone.
    assert!(a.work.doc.constraints[j].targets(&a.work.doc).contains("corner 1"));
    assert!(crate::project::constraints::first_dimension_scales(&a.work.doc, i).is_none());
}

#[test]
fn a_new_value_moves_the_right_side_and_nothing_else() {
    let mut a = app();
    let (left, right, above) = (disc(&mut a, [2.0, 5.0], 0.3), disc(&mut a, [6.0, 5.0], 0.3), disc(&mut a, [2.0, 9.0], 0.3));
    assert!(a.add_constraint(Kind::Distance, &[Elem::Centre { v: left }, Elem::Centre { v: above }]));
    // Picked left first: the order doesn't matter, the left one still stays.
    assert!(a.add_constraint(Kind::Distance, &[Elem::Centre { v: left }, Elem::Centre { v: right }]));
    assert!(a.set_dimension(1, 6.0));
    a.maintain_constraints();
    let near = |p: P, q: P| (p[0] - q[0]).hypot(p[1] - q[1]) < 1e-3;
    assert!(near(circle_of(&a, left).0, [2.0, 5.0]), "the left one stays: {:?}", circle_of(&a, left).0);
    assert!(near(circle_of(&a, above).0, [2.0, 9.0]), "a shape outside the dimension stays");
    assert!(near(circle_of(&a, right).0, [8.0, 5.0]), "the right one moves: {:?}", circle_of(&a, right).0);
}

#[test]
fn a_line_grows_from_its_left_end() {
    let mut a = app();
    // Drawn right to left: still its left end stays.
    let l = line(&mut a, [5.0, 2.0], [2.0, 2.0]);
    assert!(a.make_dimension(&[seg(l)], DimMode::Smart));
    assert!(a.set_dimension(0, 6.0));
    a.maintain_constraints();
    let p = pts(&a, l);
    let (lo, hi) = if p[0][0] < p[1][0] { (p[0], p[1]) } else { (p[1], p[0]) };
    assert!((lo[0] - 2.0).abs() < 1e-3 && (lo[1] - 2.0).abs() < 1e-3, "left end stays: {lo:?}");
    assert!((hi[0] - 8.0).abs() < 1e-3, "grows right: {hi:?}");
}
