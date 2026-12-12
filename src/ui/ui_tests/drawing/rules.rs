//! Rules between shapes: adding them, dragging under them, why one is refused.

use super::*;

#[test]
fn a_rule_is_added_by_clicking_on_the_sheet() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    for (x, r) in [(3.0, 0.5), (7.0, 1.0)] {
        let c = [x, 5.0];
        h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle(c, r))], Prim::Circle { c, r });
    }
    h.run();
    click(&mut h, "Drawing constraints");
    click(&mut h, "Concentric");
    let (a, b) = (h.state().drawing.view2d.camera.to_screen([3.0, 5.0]), h.state().drawing.view2d.camera.to_screen([7.0, 5.0]));
    click_at(&mut h, a);
    assert_eq!(h.state().drawing.rules.picks.len(), 1);
    click_at(&mut h, b);
    assert_eq!(h.state().work.doc.constraints.len(), 1);
    let centres: Vec<_> = h.state().work.doc.vectors.iter().map(|v| crate::geom::as_circle(&v.paths[0]).unwrap().0).collect();
    assert!((centres[0][0] - centres[1][0]).hypot(centres[0][1] - centres[1][1]) < 1e-3, "{centres:?}");
    // The rules are listed in their own window.
    click(&mut h, "Rules in this drawing (1)...");
    click(&mut h, "Remove rule 1");
    assert!(h.state().work.doc.constraints.is_empty());
}

#[test]
fn dragging_a_shape_keeps_its_rule() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let mut ids = Vec::new();
    for (x, r) in [(3.0, 0.5), (7.0, 1.0)] {
        let c = [x, 5.0];
        ids.push(h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle(c, r))], Prim::Circle { c, r }));
    }
    assert!(h.state_mut().add_constraint(Kind::Concentric, vec![Elem::Round { v: ids[0] }, Elem::Round { v: ids[1] }]));
    h.run();
    let centre = crate::geom::as_circle(&h.state().work.doc.vectors[1].paths[0]).unwrap().0;
    let (r, _) = (crate::geom::as_circle(&h.state().work.doc.vectors[1].paths[0]).unwrap().1, 0);
    let (from, to) = (
        h.state().drawing.view2d.camera.to_screen([centre[0] + r, centre[1]]),
        h.state().drawing.view2d.camera.to_screen([centre[0] + r + 2.0, centre[1] - 1.0]),
    );
    click_at(&mut h, from);
    h.state_mut().work.selection.shapes = vec![ids[1]];
    h.state_mut().work.selection.handles_on = Some(vec![ids[1]]);
    drag(&mut h, from, to);
    let centres: Vec<_> = h.state().work.doc.vectors.iter().map(|v| crate::geom::as_circle(&v.paths[0]).unwrap().0).collect();
    assert!((centres[1][0] - centre[0] - 2.0).abs() < 0.1, "the dragged circle went where it was dragged: {centres:?}");
    assert!((centres[0][0] - centres[1][0]).hypot(centres[0][1] - centres[1][1]) < 1e-3, "and the other followed: {centres:?}");
}

#[test]
fn pick_things_first_then_only_fitting_relations_apply() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let a = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::open(vec![[1.0, 2.0], [5.0, 2.0]])], Prim::Free);
    let b = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::open(vec![[1.0, 6.0], [5.0, 8.0]])], Prim::Free);
    h.run();
    click(&mut h, "Drawing constraints");
    let (p, q) = (h.state().drawing.view2d.camera.to_screen([3.0, 2.0]), h.state().drawing.view2d.camera.to_screen([3.0, 7.0]));
    click_at(&mut h, p);
    click_at(&mut h, q);
    assert_eq!(h.state().drawing.rules.picks.len(), 2);
    click(&mut h, "Parallel");
    assert_eq!(h.state().work.doc.constraints.len(), 1);
    assert!(h.state().drawing.rules.picks.is_empty());
    let dir = |id| {
        let s = h.state();
        let v = s.work.doc.vectors.iter().find(|v| v.id() == id).unwrap();
        let (a, b) = (v.paths[0].pts[0], v.paths[0].pts[1]);
        (b[1] - a[1]).atan2(b[0] - a[0])
    };
    assert!((dir(a) - dir(b)).abs() < 1e-3);
}

#[test]
fn normal_and_construction_can_be_switched_from_the_panel() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let (c, r) = ([5.0, 5.0], 1.0);
    let id = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle(c, r))], Prim::Circle { c, r });
    h.state_mut().work.selection.shapes = vec![id];
    h.run();
    click(&mut h, "Normal / construction");
    assert!(h.state().work.doc.vectors[0].construction);
    click(&mut h, "Normal / construction");
    assert!(!h.state().work.doc.vectors[0].construction);
}

#[test]
fn a_rule_on_the_shape_is_explained_when_it_wins() {
    let (mut h, id) = job_with_shape(Prim::Circle { c: [5.0, 5.0], r: 1.0 });
    assert!(h.state_mut().make_dimension(&[Elem::Round { v: id }], DimMode::Smart), "the size is fixed by a dimension");
    h.run();
    click(&mut h, "Draw circle");
    if let LeftForm::Draw(f) = &mut h.state_mut().drawing.in_hand.form {
        f.r = 2.0;
    }
    h.run();
    click(&mut h, "Apply");
    let a = h.state();
    let (_, r) = crate::geom::as_circle(&a.work.doc.vectors[0].paths[0]).unwrap();
    assert!((r - 1.0).abs() < 1e-3, "the rule holds: {r}");
    assert!(a.work.notices.status.contains("A rule on this shape"), "{}", a.work.notices.status);
    let LeftForm::Draw(f) = &a.drawing.in_hand.form else { panic!("the form is open") };
    assert!((f.r - 1.0).abs() < 1e-3, "the form shows what is really there: {}", f.r);
}

#[test]
fn a_rule_already_there_or_already_true_is_refused_with_the_reason() {
    let (mut h, id) = sketch_rect();
    let seg = |seg| Elem::Seg { v: id, path: 0, seg };
    // Asking for what squaring up the rectangle includes simply succeeds, once.
    assert!(h.state_mut().add_constraint(Kind::Horizontal, vec![seg(0)]));
    let count = h.state().work.doc.constraints.len();
    let steps = h.state().work.undo.len();
    assert!(!h.state_mut().add_constraint(Kind::Horizontal, vec![seg(0)]));
    assert!(h.state().drawing.rules.note.as_deref().unwrap().contains("already there"));
    // Opposite sides of a rectangle are parallel already.
    assert!(!h.state_mut().add_constraint(Kind::Parallel, vec![seg(0), seg(2)]));
    assert!(h.state().drawing.rules.note.as_deref().unwrap().contains("already make this true"), "{:?}", h.state().drawing.rules.note);
    assert_eq!(h.state().work.doc.constraints.len(), count);
    assert_eq!(h.state().work.undo.len(), steps, "a refusal leaves nothing to undo");
    // And its sides meet at right angles without being told.
    assert!(!h.state_mut().add_constraint(Kind::Perpendicular, vec![seg(0), seg(1)]));
}

#[test]
fn a_rule_that_would_crush_a_line_is_refused() {
    let (mut h, _) = sketch_rect();
    let line = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::open(vec![[1.0, 8.0], [5.0, 8.5]])], Prim::Free);
    let seg = Elem::Seg { v: line, path: 0, seg: 0 };
    assert!(h.state_mut().add_constraint(Kind::Horizontal, vec![seg]));
    assert!(!h.state_mut().add_constraint(Kind::Vertical, vec![seg]), "level and upright at once leaves no line");
    assert!(h.state().drawing.rules.note.as_deref().unwrap().contains("shrink"), "{:?}", h.state().drawing.rules.note);
    let pts = &h.state().work.doc.vectors.iter().find(|v| v.id() == line).unwrap().paths[0].pts;
    assert!((pts[0][0] - pts[1][0]).abs() > 3.0, "the line is untouched: {pts:?}");
}

#[test]
fn dragging_a_corner_in_the_rules_form_keeps_the_rectangle_square() {
    let (mut h, id) = sketch_rect();
    click(&mut h, "Drawing constraints");
    let (from, to) = (h.state().drawing.view2d.camera.to_screen([7.0, 6.0]), h.state().drawing.view2d.camera.to_screen([8.0, 8.0]));
    let steps = h.state().work.undo.len();
    drag(&mut h, from, to);
    assert!(is_square(h.state(), id), "{:?}", h.state().work.doc.vectors[0].paths[0].pts);
    let (_, hi) = crate::geom::bbox(&h.state().work.doc.vectors[0].paths).unwrap();
    assert!((hi[0] - 8.0).abs() < 0.05 && (hi[1] - 8.0).abs() < 0.05, "{hi:?}");
    assert_eq!(h.state().work.undo.len(), steps + 1, "one step of undo");
    h.state_mut().do_undo();
    let (_, back) = crate::geom::bbox(&h.state().work.doc.vectors[0].paths).unwrap();
    assert!((back[0] - 7.0).abs() < 1e-6, "{back:?}");
}

#[test]
fn dragging_a_side_moves_it_and_a_dimension_stops_it() {
    let (mut h, id) = sketch_rect();
    click(&mut h, "Drawing constraints");
    // The right side, by its middle.
    let (from, to) = (h.state().drawing.view2d.camera.to_screen([7.0, 5.0]), h.state().drawing.view2d.camera.to_screen([8.0, 5.0]));
    drag(&mut h, from, to);
    let (lo, hi) = crate::geom::bbox(&h.state().work.doc.vectors[0].paths).unwrap();
    assert!((hi[0] - 8.0).abs() < 0.05 && (lo[0] - 3.0).abs() < 0.05, "{lo:?} {hi:?}");
    assert!(is_square(h.state(), id));
    // With the width set, the same drag moves the whole shape instead of stretching it.
    assert!(h.state_mut().make_dimension(&[Elem::Seg { v: id, path: 0, seg: 0 }], DimMode::Smart));
    h.state_mut().drawing.rules.dim.edit = None;
    h.run();
    let (from, to) = (h.state().drawing.view2d.camera.to_screen([8.0, 5.0]), h.state().drawing.view2d.camera.to_screen([9.0, 5.0]));
    drag(&mut h, from, to);
    let (lo, hi) = crate::geom::bbox(&h.state().work.doc.vectors[0].paths).unwrap();
    assert!((hi[0] - lo[0] - 5.0).abs() < 1e-2, "the width holds: {lo:?} {hi:?}");
}

#[test]
fn a_fixed_shape_will_not_be_dragged_and_a_circle_drags_by_centre_or_edge() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().drawing.view2d.snap = false;
    h.state_mut().drawing.view2d.snap_shapes = false;
    let prim = Prim::Circle { c: [5.0, 5.0], r: 1.0 };
    let id = h.state_mut().work.doc.add_vector(prim.paths(), prim);
    h.run();
    click(&mut h, "Drawing constraints");
    // By the edge: the size changes, the centre stays.
    let (from, to) = (h.state().drawing.view2d.camera.to_screen([6.0, 5.0]), h.state().drawing.view2d.camera.to_screen([7.0, 5.0]));
    drag(&mut h, from, to);
    let (c, r) = crate::geom::as_circle(&h.state().work.doc.vectors[0].paths[0]).unwrap();
    assert!((r - 2.0).abs() < 0.05 && (c[0] - 5.0).abs() < 0.01, "{c:?} {r}");
    // By the centre: it moves, at the same size.
    let (from, to) = (h.state().drawing.view2d.camera.to_screen([5.0, 5.0]), h.state().drawing.view2d.camera.to_screen([6.0, 6.0]));
    drag(&mut h, from, to);
    let (c, r2) = crate::geom::as_circle(&h.state().work.doc.vectors[0].paths[0]).unwrap();
    assert!((c[0] - 6.0).abs() < 0.05 && (r2 - r).abs() < 0.01, "{c:?} {r2}");
    // Locked in place, the centre no longer follows.
    assert!(h.state_mut().add_constraint(Kind::Fixed, vec![Elem::Centre { v: id }]));
    h.run();
    let (from, to) = (h.state().drawing.view2d.camera.to_screen([6.0, 6.0]), h.state().drawing.view2d.camera.to_screen([8.0, 8.0]));
    drag(&mut h, from, to);
    let (c, _) = crate::geom::as_circle(&h.state().work.doc.vectors[0].paths[0]).unwrap();
    assert!((c[0] - 6.0).abs() < 0.05, "{c:?}");
}

#[test]
fn a_click_without_moving_still_only_picks_and_leaves_no_undo_step() {
    let (mut h, _) = sketch_rect();
    click(&mut h, "Drawing constraints");
    let steps = h.state().work.undo.len();
    let at = h.state().drawing.view2d.camera.to_screen([7.0, 5.0]);
    click_at(&mut h, at);
    assert_eq!(h.state().drawing.rules.picks.len(), 1);
    assert_eq!(h.state().work.undo.len(), steps);
}

#[test]
fn badges_stay_clear_of_dimensions_and_each_other_and_can_be_chosen_and_deleted() {
    let (mut h, id) = sketch_rect();
    assert!(h.state_mut().make_dimension(&[Elem::Seg { v: id, path: 0, seg: 1 }], DimMode::Smart));
    h.state_mut().drawing.rules.dim.edit = None;
    click(&mut h, "Drawing constraints");
    let chips = h.state().rule_chips();
    assert_eq!(chips.len(), 4, "the square corners of the rectangle");
    for (i, (_, a)) in chips.iter().enumerate() {
        for (_, b) in &chips[i + 1..] {
            assert!(!a.intersects(*b), "{a:?} {b:?}");
        }
    }
    let labels: Vec<_> = h.state().work.doc.constraints.iter().filter(|c| c.kind.has_value()).collect();
    assert_eq!(labels.len(), 1);
    // Click a badge: its rule is chosen, not the shape; Delete takes only the rule.
    let (rule, r) = chips[0];
    let count = h.state().work.doc.constraints.len();
    click_at(&mut h, r.center());
    assert_eq!(h.state().drawing.rules.selected, Some(rule));
    assert!(h.state().drawing.rules.picks.is_empty());
    h.key_press(egui::Key::Delete);
    h.run();
    assert_eq!(h.state().work.doc.constraints.len(), count - 1);
    assert_eq!(h.state().work.doc.vectors.len(), 1, "the shape stays");
    assert_eq!(h.state().drawing.rules.selected, None);
    let _ = Kind::Fixed;
}

#[test]
fn the_form_tells_what_to_do_and_why_a_rule_was_refused() {
    let (mut h, id) = sketch_rect();
    click(&mut h, "Drawing constraints");
    h.get_by_label("Click things on the sheet, or drag them to see what can still move. The rules that fit stay lit.");
    assert!(h.state_mut().add_constraint(Kind::Horizontal, vec![Elem::Seg { v: id, path: 0, seg: 0 }]));
    assert!(!h.state_mut().add_constraint(Kind::Horizontal, vec![Elem::Seg { v: id, path: 0, seg: 0 }]));
    h.run();
    h.get_by_label("This horizontal rule is already there.");
    // Moving on clears it.
    let empty = h.state().drawing.view2d.camera.to_screen([0.5, 9.5]);
    click_at(&mut h, empty);
    assert!(h.state().drawing.rules.note.is_none());
}

/// The person's request: the constraints panel made clearer. Each rule says what it ties, the
/// measures and relations are apart, the line colours are explained, and the angle rule is a tile.
#[test]
fn the_rules_list_says_what_each_rule_ties() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let plate = h.state_mut().work.doc.add_vector(
        vec![crate::geom::Path::closed(crate::geom::rect([200.0, 200.0], 280.0, 200.0, 0.0))],
        Prim::Rect { c: [200.0, 200.0], w: 280.0, h: 200.0, corner: 0.0 },
    );
    let c = Prim::Circle { c: [200.0, 200.0], r: 40.0 };
    let hole = h.state_mut().work.doc.add_vector(c.paths(), c);
    h.state_mut().add_constraint(Kind::Horizontal, vec![Elem::Seg { v: plate, path: 0, seg: 0 }]);
    h.state_mut().make_dimension(&[Elem::Round { v: hole }], DimMode::Smart);
    h.state_mut().drawing.rules.dim.edit = None;
    h.state_mut().start_constraint_form();
    h.run();
    // The list is in its own window, opened from the panel.
    h.get_by_label_contains("Rules in this drawing (").click();
    h.run();
    h.get_by_label("Rectangle 1, side 1");
    h.get_by_label("Circle 1");
    h.get_by_label("Measures");
    h.get_by_label("Relations");
    assert!(h.get_all_by_label_contains("blue: can still move").count() >= 1);
    // The angle rule, among the tiles.
    click(&mut h, Kind::Angle.name());
    assert!(matches!(&h.state().drawing.in_hand.form, LeftForm::Xform(f) if f.constraint == Some(Kind::Angle)));
    assert_eq!(h.state().work.doc.vectors.label(hole), "Circle 1");
}
