//! An outline made by trimming keeps working under its rules: it stays closed, arcs stay arcs, new rules can be added.

use super::*;
use crate::project::constraints::element_at;
use crate::project::Prim;

/// Two dimensioned rectangles trimmed into one T-shaped outline, as in a real part.
fn t_shape(a: &mut App) -> (u64, u64) {
    let rect_at = |a: &mut App, c: P, w: f64, h: f64| {
        a.work.doc.add_vector(vec![Path::closed(rect(c, w, h, 0.0))], Prim::Rect { c, w, h, corner: 0.0 })
    };
    let base = rect_at(a, [5.0, 3.0], 6.0, 2.0);
    let post = rect_at(a, [5.0, 5.5], 2.0, 5.0);
    assert!(a.add_constraint(Kind::Fixed, &[Elem::Node { v: base, path: 0, node: 0 }]));
    assert!(a.make_dimension(&[Elem::Seg { v: base, path: 0, seg: 0 }], DimMode::Smart));
    assert!(a.make_dimension(&[Elem::Seg { v: base, path: 0, seg: 1 }], DimMode::Smart));
    assert!(a.make_dimension(&[Elem::Seg { v: post, path: 0, seg: 2 }], DimMode::Smart));
    assert!(a.make_dimension(&[Elem::Seg { v: post, path: 0, seg: 1 }], DimMode::Smart));
    a.drawing.rules.dim.edit = None;
    // The base's top between the post's sides, then the post's bottom inside the base.
    assert!(a.trim_at([5.0, 4.0], 0.05, false));
    assert!(a.trim_at([5.0, 3.0], 0.05, false));
    a.rejoin_all(0.01);
    for _ in 0..3 {
        a.maintain_constraints();
    }
    (base, post)
}

fn dim_on(a: &App, kind: Kind, wanted: f64) -> usize {
    a.work
        .doc
        .constraints
        .iter()
        .position(|c| c.kind == kind && (c.value - wanted).abs() < 1e-3)
        .unwrap_or_else(|| panic!("no {kind:?} of {wanted}: {:?}", a.work.doc.constraints))
}

fn ends(a: &App, id: u64) -> (P, P) {
    let p = &a.work.doc.vectors.iter().find(|v| v.id() == id).unwrap().paths[0];
    (p.pts[0], *p.pts.last().unwrap())
}

fn joined(a: &App, x: u64, y: u64) -> bool {
    let (p, q) = ends(a, x);
    let (r, s) = ends(a, y);
    let near = |u: P, v: P| (u[0] - v[0]).hypot(u[1] - v[1]) < 1e-3;
    (near(p, r) && near(q, s)) || (near(p, s) && near(q, r))
}

fn square_corners(a: &App, id: u64) -> bool {
    a.work
        .doc
        .vectors
        .iter()
        .find(|v| v.id() == id)
        .unwrap()
        .paths
        .iter()
        .all(|p| p.segments().all(|(u, v)| (u[0] - v[0]).abs() < 1e-3 || (u[1] - v[1]).abs() < 1e-3))
}

#[test]
fn after_trimming_the_outline_stays_closed_when_a_dimension_changes() {
    let mut a = app();
    let (base, post) = t_shape(&mut a);
    assert!(joined(&a, base, post), "starts joined");
    // Make the post wider: the base's cut ends must follow it.
    let i = dim_on(&a, Kind::Distance, 2.0);
    let post_width = a
        .work
        .doc
        .constraints
        .iter()
        .position(|c| c.kind == Kind::Distance && (c.value - 2.0).abs() < 1e-3 && c.items.iter().any(|e| e.vector() == post))
        .unwrap_or(i);
    assert!(a.set_dimension(post_width, 3.0));
    for _ in 0..3 {
        a.maintain_constraints();
    }
    assert!(!a.drawing.rules.conflict, "{}", a.work.notices.status);
    assert!(joined(&a, base, post), "the outline opened: {:?} {:?}", ends(&a, base), ends(&a, post));
    assert!(square_corners(&a, base) && square_corners(&a, post));
    // And the base wider too.
    let i = dim_on(&a, Kind::Distance, 6.0);
    assert!(a.set_dimension(i, 8.0));
    for _ in 0..3 {
        a.maintain_constraints();
    }
    assert!(!a.drawing.rules.conflict, "{}", a.work.notices.status);
    assert!(joined(&a, base, post), "the outline opened: {:?} {:?}", ends(&a, base), ends(&a, post));
    assert!(square_corners(&a, base) && square_corners(&a, post));
    let (lo, hi) = geom::bbox(&a.work.doc.vectors.iter().find(|v| v.id() == base).unwrap().paths).unwrap();
    assert!((hi[0] - lo[0] - 8.0).abs() < 1e-3, "{lo:?} {hi:?}");
}

#[test]
fn a_line_cut_by_another_stays_on_it_when_that_line_moves() {
    let mut a = app();
    let l = line(&mut a, [1.0, 5.0], [9.0, 5.0]);
    let wall = line(&mut a, [6.0, 1.0], [6.0, 9.0]);
    assert!(a.add_constraint(Kind::Horizontal, &[seg(l)]));
    assert!(a.add_constraint(Kind::Vertical, &[seg(wall)]));
    assert!(a.trim_at([8.0, 5.0], 0.05, false));
    a.maintain_constraints();
    a.work.selection.shapes = vec![wall];
    a.work.translate_selected(1.5, 0.0);
    a.maintain_constraints();
    let (_, end) = ends(&a, l);
    assert!((end[0] - 7.5).abs() < 1e-3, "the cut end followed the wall: {end:?}");
}

#[test]
fn trimming_without_any_rules_adds_none() {
    let mut a = app();
    line(&mut a, [1.0, 5.0], [9.0, 5.0]);
    line(&mut a, [6.0, 1.0], [6.0, 9.0]);
    assert!(a.trim_at([8.0, 5.0], 0.05, false));
    assert!(a.work.doc.constraints.is_empty());
}

#[test]
fn a_cut_circle_stays_a_true_arc_when_its_rules_change() {
    let mut a = app();
    let d = disc(&mut a, [5.0, 5.0], 2.0);
    line(&mut a, [1.0, 5.0], [9.0, 5.0]);
    assert!(a.make_dimension(&[Elem::Round { v: d }], DimMode::Smart));
    a.drawing.rules.dim.edit = None;
    assert!(a.trim_at([5.0, 7.0], 0.05, false));
    a.maintain_constraints();
    assert_eq!(a.work.doc.constraints.iter().filter(|c| c.kind == Kind::Diameter).count(), 1, "{:?}", a.work.doc.constraints);
    let i = dim_on(&a, Kind::Diameter, 4.0);
    assert!(a.set_dimension(i, 6.0));
    for _ in 0..3 {
        a.maintain_constraints();
    }
    assert!(!a.drawing.rules.conflict, "{}", a.work.notices.status);
    let v = a.work.doc.vectors.iter().find(|v| v.id() == d).unwrap();
    let (c, r) = crate::project::constraints::arc_fit(v).expect("still an arc");
    assert!((r - 3.0).abs() < 1e-2, "{r}");
    for p in &v.paths[0].pts {
        assert!(((p[0] - c[0]).hypot(p[1] - c[1]) - r).abs() < 1e-3, "every point is on the arc: {p:?}");
    }
}

#[test]
fn an_arc_can_take_new_rules_after_a_trim() {
    let mut a = app();
    let d = disc(&mut a, [5.0, 5.0], 2.0);
    let e = disc(&mut a, [9.0, 9.0], 0.5);
    let cutter = line(&mut a, [1.0, 5.0], [9.0, 5.0]);
    a.work.doc.constraints.clear();
    assert!(a.trim_at([5.0, 7.0], 0.05, false));
    let _ = cutter;
    assert_eq!(element_at(&a.work.doc, [5.0, 3.01], 0.05, Want::Circle), Some(Elem::Round { v: d }), "the arc still counts as round");
    assert!(a.add_constraint(Kind::Concentric, &[Elem::Round { v: d }, Elem::Round { v: e }]));
    a.maintain_constraints();
    let v = a.work.doc.vectors.iter().find(|v| v.id() == d).unwrap();
    let (c, _) = crate::project::constraints::arc_fit(v).unwrap();
    assert!((c[0] - circle_of(&a, e).0[0]).abs() < 1e-3);
}

#[test]
fn a_fillet_keeps_its_shape_when_a_dimension_moves_its_edges() {
    let mut a = app();
    let (plate, _) = ruled_plate(&mut a);
    assert!(a.fillet_at([8.0, 7.0], 0.05, 0.5, crate::geom::FilletKind::Normal));
    a.maintain_constraints();
    let i = dim_on(&a, Kind::Distance, 6.0);
    assert!(a.set_dimension(i, 7.0));
    for _ in 0..3 {
        a.maintain_constraints();
    }
    assert!(!a.drawing.rules.conflict, "{}", a.work.notices.status);
    let pts = all_points(&a, plate);
    // Every point of the rounded corner stays half an inch from one centre.
    let arc: Vec<P> = pts.iter().copied().filter(|p| p[0] > 8.5 && p[1] > 6.5).collect();
    assert!(arc.len() >= 10, "{pts:?}");
    for p in arc {
        assert!(((p[0] - 8.5).hypot(p[1] - 6.5) - 0.5).abs() < 0.01, "kinked: {p:?}");
    }
}

#[test]
fn changing_a_dimension_keeps_its_first_end_where_it_is() {
    let mut a = app();
    let l = line(&mut a, [1.0, 5.0], [4.0, 5.0]);
    assert!(a.make_dimension(&[seg(l)], DimMode::Smart));
    a.drawing.rules.dim.edit = None;
    assert!(a.set_dimension(0, 6.0));
    a.maintain_constraints();
    assert_eq!(pts(&a, l)[0], [1.0, 5.0], "only the far end moves");
    assert!((pts(&a, l)[1][0] - 7.0).abs() < 1e-3);
}

#[test]
fn new_rules_and_more_changes_keep_working_after_a_trim() {
    let mut a = app();
    let (base, post) = t_shape(&mut a);
    // Swap the post's right-side height for one on its left side, picked as the mouse would.
    let right = a
        .work
        .doc
        .constraints
        .iter()
        .position(|c| c.kind == Kind::Distance && (c.value - 4.0).abs() < 1e-3 && c.items.iter().any(|e| e.vector() == post))
        .unwrap();
    a.work.doc.constraints.remove(right);
    let left = element_at(&a.work.doc, [4.0, 6.0], 0.05, Want::Line).expect("the side can still be picked");
    assert_eq!(left.vector(), post);
    assert!(a.make_dimension(&[left], DimMode::Smart));
    a.drawing.rules.dim.edit = None;
    let i = a.work.doc.constraints.len() - 1;
    assert!((a.work.doc.constraints[i].value - 4.0).abs() < 1e-3, "{}", a.work.doc.constraints[i].value);
    for (value, width) in [(6.0, 2.5), (3.0, 1.5), (5.0, 3.0)] {
        assert!(a.set_dimension(i, value));
        a.maintain_constraints();
        let w = a
            .work
            .doc
            .constraints
            .iter()
            .position(|c| c.kind == Kind::Distance && c.items.iter().any(|e| e.vector() == post) && c.items != [left])
            .unwrap();
        assert!(a.set_dimension(w, width));
        for _ in 0..3 {
            a.maintain_constraints();
        }
        assert!(!a.drawing.rules.conflict, "{value} {width}: {}", a.work.notices.status);
        assert!(joined(&a, base, post), "{value} {width}: {:?} {:?}", ends(&a, base), ends(&a, post));
        assert!(square_corners(&a, base) && square_corners(&a, post), "{value} {width}");
        let (lo, hi) = geom::bbox(&a.work.doc.vectors.iter().find(|v| v.id() == post).unwrap().paths).unwrap();
        assert!((hi[1] - lo[1] - value).abs() < 1e-3, "height {value}: {lo:?} {hi:?}");
        assert!((hi[0] - lo[0] - width).abs() < 1e-3, "width {width}: {lo:?} {hi:?}");
    }
    // Undo goes back through it all without leaving anything open.
    while a.work.undo.len() > 1 {
        a.do_undo();
        a.maintain_constraints();
    }
    assert!(!a.drawing.rules.conflict, "{}", a.work.notices.status);
}

#[test]
fn joined_ends_do_not_keep_a_second_rule_for_the_same_thing() {
    let mut a = app();
    let (base, post) = t_shape(&mut a);
    let coincident = a.work.doc.constraints.iter().filter(|c| c.kind == Kind::Coincident).count();
    assert_eq!(coincident, 2, "{:?}", a.work.doc.constraints);
    let on_line = a
        .work
        .doc
        .constraints
        .iter()
        .filter(|c| c.kind == Kind::PointOnLine && c.items[0].vector() == base && c.items[1].vector() == post)
        .count();
    assert_eq!(on_line, 0, "{:?}", a.work.doc.constraints);
}

#[test]
fn a_dimension_that_follows_from_the_others_becomes_a_reference_and_nothing_changes() {
    let mut a = app();
    let (_, post) = t_shape(&mut a);
    // The post's height is set by a dimension on its right side; its left side can't differ.
    let left = element_at(&a.work.doc, [4.0, 6.0], 0.05, Want::Line).unwrap();
    let (rules, shape) = (a.work.doc.constraints.len(), all_points(&a, post));
    assert!(a.make_dimension(&[left], DimMode::Smart));
    assert!(a.work.notices.status.contains("reference"), "{}", a.work.notices.status);
    assert_eq!(a.work.doc.constraints.len(), rules + 1);
    assert!(a.work.doc.constraints.last().unwrap().driven);
    a.maintain_constraints();
    assert!(!a.drawing.rules.conflict, "nothing turns red");
    assert_eq!(all_points(&a, post), shape);
}
