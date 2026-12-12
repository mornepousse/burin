//! Rules stay on their edges when a ruled shape is trimmed, filleted, grouped or joined.

use super::*;

fn on_plate_outline(p: P) -> bool {
    let on_x = (p[0] - 2.0).abs() < 1e-3 || (p[0] - 8.0).abs() < 1e-3;
    let on_y = (p[1] - 3.0).abs() < 1e-3 || (p[1] - 7.0).abs() < 1e-3;
    (on_x && (3.0 - 1e-3..=7.0 + 1e-3).contains(&p[1])) || (on_y && (2.0 - 1e-3..=8.0 + 1e-3).contains(&p[0]))
}

#[test]
fn trimming_a_ruled_rectangle_leaves_the_rest_exactly_where_it_was() {
    let mut a = app();
    let (plate, _) = ruled_plate(&mut a);
    // Remove the bottom side's left half: its corner is fixed, and its length had a dimension.
    assert!(a.trim_at([3.0, 3.0], 0.1, false));
    for _ in 0..3 {
        a.maintain_constraints();
    }
    assert!(!a.drawing.rules.conflict, "{}", a.work.notices.status);
    for p in all_points(&a, plate) {
        assert!(on_plate_outline(p), "the drawing moved: {p:?}");
    }
}

#[test]
fn trimming_each_side_in_turn_never_moves_what_is_left() {
    for at in [[6.5, 3.0], [8.0, 4.0], [6.5, 7.0], [3.0, 7.0], [2.0, 4.0]] {
        let mut a = app();
        let (plate, _) = ruled_plate(&mut a);
        assert!(a.trim_at(at, 0.1, false), "{at:?}");
        for _ in 0..3 {
            a.maintain_constraints();
        }
        assert!(!a.drawing.rules.conflict, "{at:?}: {}", a.work.notices.status);
        for p in all_points(&a, plate) {
            assert!(on_plate_outline(p), "trim at {at:?} moved a point to {p:?}");
        }
    }
}

#[test]
fn rules_follow_their_edge_after_a_trim() {
    let mut a = app();
    let (plate, _) = ruled_plate(&mut a);
    assert!(a.trim_at([3.0, 7.0], 0.1, false));
    a.maintain_constraints();
    // The right side keeps its upright rule: moving its top corner must keep it upright.
    let (mut top, mut bottom) = (None, None);
    for (pi, path) in a.work.doc.vectors.iter().find(|v| v.id() == plate).unwrap().paths.iter().enumerate() {
        for (ni, q) in path.pts.iter().enumerate() {
            if (q[0] - 8.0).abs() < 1e-6 && (q[1] - 7.0).abs() < 1e-6 {
                top = Some((pi, ni));
            }
            if (q[0] - 8.0).abs() < 1e-6 && (q[1] - 3.0).abs() < 1e-6 {
                bottom = Some((pi, ni));
            }
        }
    }
    let (tp, tn) = top.unwrap();
    let (bp, bn) = bottom.unwrap();
    a.work.doc.vectors.iter_mut().find(|v| v.id() == plate).unwrap().paths[tp].pts[tn][0] = 9.0;
    a.maintain_constraints();
    let v = a.work.doc.vectors.iter().find(|v| v.id() == plate).unwrap();
    assert!((v.paths[tp].pts[tn][0] - v.paths[bp].pts[bn][0]).abs() < 1e-3, "the side stayed upright");
}

#[test]
fn a_rule_on_a_removed_edge_goes_away_and_says_so() {
    let mut a = app();
    let l = line(&mut a, [1.0, 5.0], [3.0, 5.0]);
    let keep = line(&mut a, [4.0, 5.0], [9.0, 5.0]);
    assert!(a.add_constraint(Kind::Parallel, vec![seg(l), seg(keep)]));
    assert!(a.trim_at([2.0, 5.0], 0.1, true), "shift-click deletes the line");
    a.maintain_constraints();
    assert!(a.work.doc.constraints.is_empty());
    assert!(a.work.notices.status.contains("rule"), "{}", a.work.notices.status);
    assert_eq!(pts(&a, keep), vec![[4.0, 5.0], [9.0, 5.0]]);
}

#[test]
fn a_cut_circle_keeps_its_circle_rules_without_moving() {
    let mut a = app();
    let d = disc(&mut a, [5.0, 5.0], 2.0);
    let e = disc(&mut a, [5.0, 5.0], 1.0);
    let cutter = line(&mut a, [1.0, 5.0], [9.0, 5.0]);
    assert!(a.add_constraint(Kind::Concentric, vec![Elem::Round { v: d }, Elem::Round { v: e }]));
    assert!(a.make_dimension(&[Elem::Round { v: d }], DimMode::Smart));
    a.drawing.rules.dim.edit = None;
    let before = geom::bbox(&a.work.doc.vectors.iter().find(|v| v.id() == e).unwrap().paths).unwrap();
    assert!(a.trim_at([5.0, 7.0], 0.1, false));
    a.maintain_constraints();
    assert_eq!(
        a.work.doc.constraints.iter().filter(|c| matches!(c.kind, Kind::Concentric | Kind::Diameter)).count(),
        2,
        "circle rules carry over to the arc: {:?}",
        a.work.doc.constraints
    );
    assert_eq!(geom::bbox(&a.work.doc.vectors.iter().find(|v| v.id() == e).unwrap().paths).unwrap(), before);
    let (lo, hi) = geom::bbox(&a.work.doc.vectors.iter().find(|v| v.id() == d).unwrap().paths).unwrap();
    assert!((hi[1] - 5.0).abs() < 1e-3 && (lo[1] - 3.0).abs() < 1e-3 && (hi[0] - lo[0] - 4.0).abs() < 0.01, "half a circle: {lo:?} {hi:?}");
    let _ = cutter;
}

#[test]
fn splitting_a_line_keeps_both_pieces_in_line_and_level() {
    let mut a = app();
    let l = line(&mut a, [1.0, 5.0], [9.0, 5.0]);
    let _c1 = line(&mut a, [4.0, 1.0], [4.0, 9.0]);
    let _c2 = line(&mut a, [6.0, 1.0], [6.0, 9.0]);
    assert!(a.add_constraint(Kind::Horizontal, vec![seg(l)]));
    assert!(a.trim_at([5.0, 5.0], 0.1, false));
    a.maintain_constraints();
    let v = a.work.doc.vectors.iter().find(|v| v.id() == l).unwrap();
    assert_eq!(v.paths.len(), 2);
    assert!(a.work.doc.constraints.iter().filter(|c| c.kind == Kind::Horizontal).count() >= 2, "{:?}", a.work.doc.constraints);
    assert!(a.work.doc.constraints.iter().any(|c| c.kind == Kind::Collinear), "{:?}", a.work.doc.constraints);
    // Lifting one piece lifts the other.
    a.work.doc.vectors.iter_mut().find(|v| v.id() == l).unwrap().paths[0].pts[0][1] = 6.0;
    a.maintain_constraints();
    let v = a.work.doc.vectors.iter().find(|v| v.id() == l).unwrap();
    let ys: Vec<f64> = v.paths.iter().flat_map(|p| p.pts.iter().map(|q| q[1])).collect();
    assert!(ys.iter().all(|y| (y - ys[0]).abs() < 1e-3), "{ys:?}");
}

#[test]
fn a_dimension_on_a_trimmed_line_shows_its_new_length() {
    let mut a = app();
    let l = line(&mut a, [1.0, 5.0], [9.0, 5.0]);
    let _c = line(&mut a, [6.0, 1.0], [6.0, 9.0]);
    assert!(a.make_dimension(&[seg(l)], DimMode::Smart));
    a.drawing.rules.dim.edit = None;
    assert!(a.trim_at([8.0, 5.0], 0.1, false));
    a.maintain_constraints();
    assert_eq!(pts(&a, l), vec![[1.0, 5.0], [6.0, 5.0]], "stays where the cut left it");
    let d = a.work.doc.constraints.iter().find(|c| c.kind == Kind::Distance).unwrap();
    assert!((d.value - 5.0).abs() < 1e-6, "{}", d.value);
}

#[test]
fn equal_on_a_shortened_line_is_dropped_rather_than_stretching_the_other() {
    let mut a = app();
    let l = line(&mut a, [1.0, 5.0], [9.0, 5.0]);
    let m = line(&mut a, [1.0, 8.0], [9.0, 8.0]);
    let _c = line(&mut a, [6.0, 1.0], [6.0, 6.0]);
    assert!(a.add_constraint(Kind::Equal, vec![seg(l), seg(m)]));
    assert!(a.trim_at([8.0, 5.0], 0.1, false));
    a.maintain_constraints();
    assert!(a.work.doc.constraints.is_empty());
    assert_eq!(pts(&a, m), vec![[1.0, 8.0], [9.0, 8.0]]);
}

#[test]
fn closing_the_trim_form_rejoins_without_breaking_rules() {
    let mut a = app();
    let (plate, _) = ruled_plate(&mut a);
    assert!(a.trim_at([3.0, 3.0], 0.1, false));
    let rules = a.work.doc.constraints.len();
    a.rejoin_all(0.01);
    for _ in 0..3 {
        a.maintain_constraints();
    }
    assert_eq!(a.work.doc.constraints.len(), rules);
    assert!(!a.drawing.rules.conflict);
    for p in all_points(&a, plate) {
        assert!(on_plate_outline(p), "{p:?}");
    }
}

#[test]
fn a_fillet_keeps_the_rules_on_the_other_edges() {
    let mut a = app();
    let (plate, _) = ruled_plate(&mut a);
    // Round the far corner, away from the fixed one.
    assert!(a.fillet_at([8.0, 7.0], 0.1, 0.5, crate::geom::FilletKind::Normal));
    for _ in 0..3 {
        a.maintain_constraints();
    }
    assert!(!a.drawing.rules.conflict, "{}", a.work.notices.status);
    let (lo, hi) = geom::bbox(&a.work.doc.vectors.iter().find(|v| v.id() == plate).unwrap().paths).unwrap();
    assert!(
        (lo[0] - 2.0).abs() < 1e-3 && (hi[0] - 8.0).abs() < 1e-3 && (lo[1] - 3.0).abs() < 1e-3 && (hi[1] - 7.0).abs() < 1e-3,
        "{lo:?} {hi:?}"
    );
}

#[test]
fn group_ungroup_and_join_keep_rules_on_the_same_edges() {
    let mut a = app();
    let l1 = line(&mut a, [1.0, 1.0], [3.0, 1.0]);
    let l2 = line(&mut a, [3.0, 1.0], [5.0, 4.0]);
    assert!(a.add_constraint(Kind::Horizontal, vec![seg(l1)]));
    a.work.selection.shapes = vec![l1, l2];
    a.group_selected();
    a.maintain_constraints();
    assert_eq!(a.work.doc.constraints.len(), 1, "{}", a.work.notices.status);
    a.ungroup_selected();
    a.maintain_constraints();
    assert_eq!(a.work.doc.constraints.len(), 1, "{}", a.work.notices.status);
    a.join_with(0.01);
    a.maintain_constraints();
    assert_eq!(a.work.doc.constraints.len(), 1, "{}", a.work.notices.status);
    let v = &a.work.doc.vectors[0];
    assert_eq!(v.paths[0].pts.len(), 3);
    assert!(v.paths[0].pts.iter().any(|p| p[0] == 5.0 && p[1] == 4.0), "the slanted part is untouched");
}

#[test]
fn undo_after_a_trim_brings_shape_and_rules_back() {
    let mut a = app();
    let (plate, _) = ruled_plate(&mut a);
    let rules = a.work.doc.constraints.clone();
    let shape = all_points(&a, plate);
    assert!(a.trim_at([3.0, 3.0], 0.1, false));
    a.do_undo();
    a.maintain_constraints();
    assert_eq!(a.work.doc.constraints, rules);
    assert_eq!(all_points(&a, plate), shape);
}
