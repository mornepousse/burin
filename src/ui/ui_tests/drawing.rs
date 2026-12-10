//! Drawing, selecting and changing shapes: tools, rules, dimensions, pieces, guides.

use super::*;

#[test]
fn select_move_and_undo_with_the_mouse() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    click(&mut h, "Draw rectangle");
    let (a, b) = {
        let s = h.state();
        (s.to_screen([2.0, 2.0]), s.to_screen([4.0, 3.0]))
    };
    drag(&mut h, a, b);
    assert_eq!(h.state().doc.vectors.len(), 1);
    click(&mut h, "Close");

    // Click on empty sheet clears, click on the edge selects.
    let empty = h.state().to_screen([8.0, 8.0]);
    click_at(&mut h, empty);
    assert!(h.state().selected.is_empty());
    let edge = h.state().to_screen([3.0, 2.0]);
    click_at(&mut h, edge);
    assert_eq!(h.state().selected.len(), 1);
    // A second click shows its handles: only then can it be dragged.
    click_at(&mut h, edge);
    assert!(h.state().handles_on.is_some());

    // Drag it by one unit to the right.
    let (from, to) = {
        let s = h.state();
        (s.to_screen([2.5, 2.0]), s.to_screen([3.5, 2.0]))
    };
    drag(&mut h, from, to);
    let (lo, _) = h.state().selected_bbox().unwrap();
    assert!((lo[0] - 3.0).abs() < 0.03, "moved to {lo:?}");

    click(&mut h, "Undo");
    let (lo, _) = h.state().selected_bbox().unwrap();
    assert!((lo[0] - 2.0).abs() < 0.03, "undo put it back, {lo:?}");
}

#[test]
fn lines_tool_builds_a_closed_shape() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    click(&mut h, "Draw lines");
    for p in [[2.0, 2.0], [5.0, 2.0], [5.0, 5.0]] {
        let at = h.state().to_screen(p);
        click_at(&mut h, at);
    }
    let start = h.state().to_screen([2.0, 2.0]);
    click_at(&mut h, start);
    let a = h.state();
    assert_eq!(a.doc.vectors.len(), 1, "clicking the first point closes the shape");
    assert!(a.doc.vectors[0].paths[0].closed);
    assert_eq!(a.doc.vectors[0].paths[0].pts.len(), 3);
}

/// With a point placed, digits typed over the sheet say where the next one goes; Up and Down
/// choose what they say, and Backspace takes the last point back.
#[test]
fn a_lines_next_point_is_typed_at_the_pointer() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    click(&mut h, "Draw lines");
    let at = h.state().to_screen([2.0, 2.0]);
    click_at(&mut h, at);
    let start = h.state().line_points().unwrap()[0];
    let type_in = |h: &mut Harness<'static, App>, text: &str| {
        h.event(egui::Event::Text(text.into()));
        h.run();
        h.key_press(egui::Key::Enter);
        h.run();
    };
    let off = |h: &Harness<'static, App>| {
        let p = *h.state().line_points().unwrap().last().unwrap();
        [p[0] - start[0], p[1] - start[1]]
    };
    let close = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-6;
    // Toward the pointer, held level to the right.
    let to = h.state().to_screen([6.0, 2.02]);
    h.hover_at(to);
    h.run();
    type_in(&mut h, "3");
    assert!(close(off(&h), [3.0, 0.0]), "{:?}", off(&h));
    // A length and an angle, then from the job's zero, then from the last point.
    h.key_press(egui::Key::ArrowDown);
    h.run();
    type_in(&mut h, "2,90");
    assert!(close(off(&h), [3.0, 2.0]), "{:?}", off(&h));
    h.key_press(egui::Key::ArrowDown);
    h.run();
    type_in(&mut h, "1,1");
    let zero = h.state().doc.job.origin();
    assert!(close(*h.state().line_points().unwrap().last().unwrap(), [zero[0] + 1.0, zero[1] + 1.0]));
    h.key_press(egui::Key::Backspace);
    h.run();
    assert_eq!(h.state().line_points().unwrap().len(), 3);
    h.key_press(egui::Key::ArrowDown);
    h.run();
    type_in(&mut h, "-1,0.5");
    assert!(close(off(&h), [2.0, 2.5]), "{:?}", off(&h));
    // With nothing typed, Enter ends the line as before.
    h.key_press(egui::Key::Enter);
    h.run();
    assert_eq!(h.state().doc.vectors.len(), 1);
    assert_eq!(h.state().doc.vectors[0].paths[0].pts.len(), 4);
    assert!(h.state().typed.is_empty());
}

/// A point placed with the button held and dragged bends the line: the shape is a curve.
#[test]
fn pulling_a_point_bends_the_line() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    click(&mut h, "Draw lines");
    let at = h.state().to_screen([2.0, 2.0]);
    click_at(&mut h, at);
    let (from, to) = (h.state().to_screen([5.0, 4.0]), h.state().to_screen([6.0, 4.0]));
    drag(&mut h, from, to);
    let at = h.state().to_screen([8.0, 2.0]);
    click_at(&mut h, at);
    assert_eq!(h.state().line_points().unwrap().len(), 3);
    h.key_press(egui::Key::Enter);
    h.run();
    let Prim::Bezier { anchors, closed } = &h.state().doc.vectors[0].prim else { panic!("a curve") };
    assert!(!closed && anchors.len() == 3);
    assert!(anchors[1].smooth && (anchors[1].on[0] - anchors[1].at[0] - 1.0).abs() < 0.1, "{:?}", anchors[1]);
    assert!(!anchors[0].smooth && !anchors[2].smooth);
    // The next line starts straight.
    let at = h.state().to_screen([1.0, 1.0]);
    click_at(&mut h, at);
    assert!(h.state().line_tool.bends.is_empty());
}

#[test]
fn transform_forms_open_from_the_panel_and_apply() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let id = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([3.0, 3.0], 2.0, 2.0, 0.0))], Prim::Free);
    h.state_mut().selected = vec![id];
    h.run();
    for label in [
        "Move",
        "Set size",
        "Rotate",
        "Mirror",
        "Alignment tools",
        "Offset",
        "Array copy",
        "Circular copy",
        "Copy along vectors",
        "Nest parts",
        "Join vectors",
        "Create fillets",
        "Trim lines",
        "Vector validator",
        "Dimensions",
        "Text on a curve",
    ] {
        click(&mut h, label);
        assert!(matches!(h.state().left, LeftForm::Xform(_)), "{label}");
        h.get_all_by_label("Close").next().unwrap().click();
        h.run();
        assert!(matches!(h.state().left, LeftForm::None), "{label} closes");
    }
    click(&mut h, "Mirror");
    click(&mut h, "Right");
    let (lo, _) = h.state().selected_bbox().unwrap();
    assert!((lo[0] - 4.0).abs() < 1e-9, "mirrored across the right edge: {lo:?}");
}

#[test]
fn fillet_form_rounds_the_clicked_corner() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([5.0, 5.0], 4.0, 4.0, 0.0))], Prim::Free);
    h.run();
    click(&mut h, "Create fillets");
    let corner = h.state().to_screen([3.0, 3.0]);
    click_at(&mut h, corner);
    assert!(h.state().doc.vectors[0].paths[0].pts.len() > 10);
}

#[test]
fn material_setup_cancel_restores_values() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().right_open = true;
    h.run();
    click(&mut h, "Set ...");
    assert!(matches!(h.state().right, RightMode::Material(_)));
    h.state_mut().doc.job.thickness = 2.0;
    h.run();
    click(&mut h, "Cancel");
    assert_eq!(h.state().doc.job.thickness, 0.5);
}

#[test]
fn a_rule_is_added_by_clicking_on_the_sheet() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    for (x, r) in [(3.0, 0.5), (7.0, 1.0)] {
        let c = [x, 5.0];
        h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle(c, r))], Prim::Circle { c, r });
    }
    h.run();
    click(&mut h, "Drawing constraints");
    click(&mut h, "Concentric");
    let (a, b) = (h.state().to_screen([3.0, 5.0]), h.state().to_screen([7.0, 5.0]));
    click_at(&mut h, a);
    assert_eq!(h.state().rules.picks.len(), 1);
    click_at(&mut h, b);
    assert_eq!(h.state().doc.constraints.len(), 1);
    let centres: Vec<_> = h.state().doc.vectors.iter().map(|v| crate::geom::as_circle(&v.paths[0]).unwrap().0).collect();
    assert!((centres[0][0] - centres[1][0]).hypot(centres[0][1] - centres[1][1]) < 1e-3, "{centres:?}");
    // The rules are listed in their own window.
    click(&mut h, "Rules in this drawing (1)...");
    click(&mut h, "Remove rule 1");
    assert!(h.state().doc.constraints.is_empty());
}

#[test]
fn dragging_a_shape_keeps_its_rule() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let mut ids = Vec::new();
    for (x, r) in [(3.0, 0.5), (7.0, 1.0)] {
        let c = [x, 5.0];
        ids.push(h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle(c, r))], Prim::Circle { c, r }));
    }
    use crate::ui::drawing::constraints::{Elem, Kind};
    assert!(h.state_mut().add_constraint(Kind::Concentric, vec![Elem::Round { v: ids[0] }, Elem::Round { v: ids[1] }]));
    h.run();
    let centre = crate::geom::as_circle(&h.state().doc.vectors[1].paths[0]).unwrap().0;
    let (r, _) = (crate::geom::as_circle(&h.state().doc.vectors[1].paths[0]).unwrap().1, 0);
    let (from, to) = (h.state().to_screen([centre[0] + r, centre[1]]), h.state().to_screen([centre[0] + r + 2.0, centre[1] - 1.0]));
    click_at(&mut h, from);
    h.state_mut().selected = vec![ids[1]];
    h.state_mut().handles_on = Some(vec![ids[1]]);
    drag(&mut h, from, to);
    let centres: Vec<_> = h.state().doc.vectors.iter().map(|v| crate::geom::as_circle(&v.paths[0]).unwrap().0).collect();
    assert!((centres[1][0] - centre[0] - 2.0).abs() < 0.1, "the dragged circle went where it was dragged: {centres:?}");
    assert!((centres[0][0] - centres[1][0]).hypot(centres[0][1] - centres[1][1]) < 1e-3, "and the other followed: {centres:?}");
}

#[test]
fn the_grid_button_turns_on_a_grid_with_real_contrast() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    assert!(!h.state().view2d.grid);
    click(&mut h, "Show grid");
    assert!(h.state().view2d.grid);
    let (fine, bold) = h.state().grid_steps();
    assert!(fine > 0.0 && (bold / fine - 5.0).abs() < 1e-9);
    assert!(fine * h.state().view2d.scale as f64 >= 16.0, "fine lines are far enough apart to see");
    let gap = |a: egui::Color32, b: egui::Color32| (a.r() as i32 - b.r() as i32).abs();
    use crate::ui::theme::*;
    assert!(gap(GRID_FINE, SHEET) >= 15, "fine lines stand out from the sheet");
    assert!(gap(GRID_BOLD, SHEET) >= 40, "bold lines stand out more");
    assert!(gap(GRID_BOLD_DARK(), WORKSPACE()) >= 20, "and around the sheet too");
    click(&mut h, "Show grid");
    assert!(!h.state().view2d.grid);
}

#[test]
fn smart_dimension_with_clicks_then_type_a_value() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let id = h.state_mut().doc.add_vector(vec![crate::geom::Path::open(vec![[2.0, 5.0], [6.0, 5.0]])], Prim::Free);
    h.run();
    click(&mut h, "Smart dimension");
    let (on, off) = (h.state().to_screen([4.0, 5.0]), h.state().to_screen([4.0, 8.0]));
    click_at(&mut h, on);
    assert_eq!(h.state().rules.picks.len(), 1);
    click_at(&mut h, off);
    assert_eq!(h.state().doc.constraints.len(), 1);
    assert!(h.state().dim.edit.is_some());
    h.state_mut().dim.text = "7".into();
    h.run();
    click(&mut h, "Set Value");
    assert!(h.state().dim.edit.is_none());
    h.run();
    let v = h.state().doc.vectors.iter().find(|v| v.id == id).unwrap();
    let (a, b) = (v.paths[0].pts[0], v.paths[0].pts[1]);
    assert!(((b[0] - a[0]).hypot(b[1] - a[1]) - 7.0).abs() < 1e-3);
}

#[test]
fn double_clicking_a_dimension_reopens_its_value_and_dragging_moves_its_label() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let id = h.state_mut().doc.add_vector(vec![crate::geom::Path::open(vec![[2.0, 5.0], [6.0, 5.0]])], Prim::Free);
    use crate::ui::drawing::constraints::{DimMode, Elem};
    assert!(h.state_mut().make_dimension(&[Elem::Seg { v: id, path: 0, seg: 0 }], DimMode::Smart));
    h.state_mut().dim.edit = None;
    h.run();
    let label = h.state().dim_parts(&h.state().doc.constraints[0]).unwrap().label;
    h.hover_at(label);
    h.run();
    drag(&mut h, label, label + vec2(0.0, -40.0));
    let moved = h.state().dim_parts(&h.state().doc.constraints[0]).unwrap().label;
    assert!((moved.y - (label.y - 40.0)).abs() < 2.0, "{label:?} -> {moved:?}");
    h.state_mut().open_dimension(0);
    assert_eq!(h.state().dim.edit, Some(0));
    assert_eq!(h.state().dim.text, "4.0");
}

#[test]
fn pick_things_first_then_only_fitting_relations_apply() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let a = h.state_mut().doc.add_vector(vec![crate::geom::Path::open(vec![[1.0, 2.0], [5.0, 2.0]])], Prim::Free);
    let b = h.state_mut().doc.add_vector(vec![crate::geom::Path::open(vec![[1.0, 6.0], [5.0, 8.0]])], Prim::Free);
    h.run();
    click(&mut h, "Drawing constraints");
    let (p, q) = (h.state().to_screen([3.0, 2.0]), h.state().to_screen([3.0, 7.0]));
    click_at(&mut h, p);
    click_at(&mut h, q);
    assert_eq!(h.state().rules.picks.len(), 2);
    click(&mut h, "Parallel");
    assert_eq!(h.state().doc.constraints.len(), 1);
    assert!(h.state().rules.picks.is_empty());
    let dir = |id| {
        let s = h.state();
        let v = s.doc.vectors.iter().find(|v| v.id == id).unwrap();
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
    let id = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle(c, r))], Prim::Circle { c, r });
    h.state_mut().selected = vec![id];
    h.run();
    click(&mut h, "Normal / construction");
    assert!(h.state().doc.vectors[0].construction);
    click(&mut h, "Normal / construction");
    assert!(!h.state().doc.vectors[0].construction);
}

#[test]
fn trimming_a_ruled_shape_with_the_mouse_leaves_it_in_place() {
    use crate::ui::drawing::constraints::{DimMode, Elem, Kind};
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let plate = h.state_mut().doc.add_vector(
        vec![crate::geom::Path::closed(crate::geom::rect([5.0, 5.0], 6.0, 4.0, 0.0))],
        Prim::Rect { c: [5.0, 5.0], w: 6.0, h: 4.0, corner: 0.0 },
    );
    h.state_mut().doc.add_vector(vec![crate::geom::Path::open(vec![[5.0, 1.0], [5.0, 9.0]])], Prim::Free);
    let s = h.state_mut();
    assert!(s.add_constraint(Kind::Fixed, vec![Elem::Node { v: plate, path: 0, node: 0 }]));
    assert!(s.make_dimension(&[Elem::Seg { v: plate, path: 0, seg: 0 }], DimMode::Smart));
    assert!(s.make_dimension(&[Elem::Seg { v: plate, path: 0, seg: 1 }], DimMode::Smart));
    s.dim.edit = None;
    h.run();
    click(&mut h, "Trim lines");
    // Click the top side, right of the crossing line, away from any dimension label.
    let at = h.state().to_screen([7.0, 7.0]);
    click_at(&mut h, at);
    h.get_all_by_label("Close").next().unwrap().click();
    h.run();
    h.run();
    let a = h.state();
    assert!(!a.rules.conflict, "{}", a.status);
    let v = a.doc.vectors.iter().find(|v| v.id == plate).unwrap();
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
fn the_value_box_explains_a_refused_value_and_stays_open() {
    use crate::ui::drawing::constraints::{DimMode, Elem, Kind};
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let l = h.state_mut().doc.add_vector(vec![crate::geom::Path::open(vec![[2.0, 5.0], [6.0, 5.0]])], Prim::Free);
    let s = h.state_mut();
    assert!(s.add_constraint(Kind::Fixed, vec![Elem::Node { v: l, path: 0, node: 0 }]));
    assert!(s.make_dimension(&[Elem::Seg { v: l, path: 0, seg: 0 }], DimMode::Smart));
    assert!(s.add_constraint(Kind::Fixed, vec![Elem::Node { v: l, path: 0, node: 1 }]));
    s.dim.text = "9".into();
    h.run();
    click(&mut h, "Set Value");
    assert!(h.state().dim.edit.is_some(), "the box stays open");
    assert!(h.state().dim.error.as_deref().unwrap_or("").contains("can't be 9"), "{:?}", h.state().dim.error);
    click(&mut h, "Keep As Is");
    assert!(h.state().dim.edit.is_none());
    assert!(h.state().dim.error.is_none());
    assert!(!h.state().rules.conflict);
}

#[test]
fn holding_the_button_down_on_a_line_trims_it_straight_away() {
    let mut h = trim_setup();
    let at = h.state().to_screen([7.0, 5.0]);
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
    assert_eq!(h.state().undo.len(), 1);
}

#[test]
fn sweeping_with_the_button_down_trims_every_line_crossed_and_undoes_as_one() {
    let mut h = trim_setup();
    let (from, to) = (h.state().to_screen([7.0, 2.0]), h.state().to_screen([7.0, 8.0]));
    let before = h.state().undo.len();
    drag(&mut h, from, to);
    assert_eq!(right_ends(&h), vec![5.0, 5.0, 5.0], "all three were swept");
    assert_eq!(h.state().undo.len(), before + 1, "one sweep is one undo");
    h.state_mut().do_undo();
    h.run();
    assert_eq!(right_ends(&h), vec![9.0, 9.0, 9.0]);
}

#[test]
fn a_quick_click_still_trims_exactly_once() {
    let mut h = trim_setup();
    let at = h.state().to_screen([7.0, 5.0]);
    click_at(&mut h, at);
    assert_eq!(right_ends(&h), vec![9.0, 5.0, 9.0]);
    assert_eq!(h.state().undo.len(), 1);
    // The piece that is left isn't touched by a click on empty sheet.
    let empty = h.state().to_screen([7.0, 6.0]);
    click_at(&mut h, empty);
    assert_eq!(right_ends(&h), vec![9.0, 5.0, 9.0]);
}

#[test]
fn a_sweep_that_starts_on_a_dimension_label_still_trims() {
    use crate::ui::drawing::constraints::{DimMode, Elem};
    let mut h = trim_setup();
    let id = h.state().doc.vectors[0].id;
    assert!(h.state_mut().make_dimension(&[Elem::Seg { v: id, path: 0, seg: 0 }], DimMode::Smart));
    h.state_mut().dim.edit = None;
    h.run();
    let label = h.state().dim_parts(&h.state().doc.constraints[0]).unwrap().label;
    let to = h.state().to_screen([5.0 + 3.0, 5.0 - 3.0]);
    let place_before = h.state().doc.constraints[0].place;
    drag(&mut h, label, to);
    assert_eq!(h.state().doc.constraints[0].place, place_before, "the label didn't move");
    assert_eq!(right_ends(&h)[0], 5.0, "and the line it crossed was trimmed");
}

#[test]
fn a_long_press_counts_as_a_click_for_the_other_sheet_tools() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([5.0, 5.0], 4.0, 4.0, 0.0))], Prim::Free);
    h.run();
    click(&mut h, "Create fillets");
    let corner = h.state().to_screen([3.0, 3.0]);
    h.hover_at(corner);
    h.run();
    h.drag_at(corner);
    // Let far more than the usual click time go by while the button is down.
    std::thread::sleep(std::time::Duration::from_millis(5));
    h.run_steps(30);
    h.drop_at(corner);
    h.run();
    assert!(h.state().doc.vectors[0].paths[0].pts.len() > 10, "the fillet happened");
}

#[test]
fn the_trace_form_walks_from_nothing_to_vectors() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    click(&mut h, "Trace bitmap");
    assert!(matches!(h.state().left, LeftForm::Trace(_)));
    h.get_by_label("Import a picture to fit vectors to.");
    let (w, size) = (60usize, 60usize);
    let mut rgba = vec![255u8; w * size * 4];
    for y in 15..45 {
        for x in 15..45 {
            let i = (y * w + x) * 4;
            rgba[i..i + 3].copy_from_slice(&[0, 0, 0]);
        }
    }
    h.state_mut().place_bitmap(
        "square".into(),
        "square".into(),
        crate::ui::drawing::bitmap::Image { w, h: size, rgba: std::sync::Arc::new(rgba) },
    );
    h.run();
    click(&mut h, "Preview");
    assert_eq!(h.state().pictures.trace_preview.len(), 1);
    assert!(h.state().doc.vectors.is_empty(), "a preview draws nothing yet");
    click(&mut h, "Apply");
    assert_eq!(h.state().doc.vectors.len(), 1);
    assert!(h.state().doc.vectors[0].paths[0].closed);
    h.get_all_by_label("Close").next().unwrap().click();
    h.run();
    assert!(matches!(h.state().left, LeftForm::None));
    assert!(h.state().pictures.trace_preview.is_empty());
}

#[test]
fn dragging_a_distort_corner_reshapes_the_object() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let id = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([5.0, 5.0], 4.0, 4.0, 0.0))], Prim::Free);
    h.state_mut().selected = vec![id];
    h.run();
    click(&mut h, "Distort object");
    h.get_by_label("Selected vectors are valid.");
    click(&mut h, "Apply");
    assert!(h.state().envelope.is_some());
    let (from, to) = (h.state().to_screen([7.0, 7.0]), h.state().to_screen([9.0, 8.0]));
    drag(&mut h, from, to);
    let (_, hi) = crate::geom::bbox(&h.state().doc.vectors[0].paths).unwrap();
    assert!((hi[0] - 9.0).abs() < 0.05 && (hi[1] - 8.0).abs() < 0.05, "{hi:?}");
    click(&mut h, "Bake Distortion");
    assert!(h.state().envelope.is_none());
    let (_, still) = crate::geom::bbox(&h.state().doc.vectors[0].paths).unwrap();
    assert!((still[0] - 9.0).abs() < 0.05, "the new form stays");
}

#[test]
fn the_job_can_be_changed_from_the_drawing_tab_and_undone() {
    let mut h = job_with_square([5.0, 5.0]);
    let steps = h.state().undo.len();
    click(&mut h, "Stock & origin...");
    assert!(matches!(h.state().left, LeftForm::Job { first: false, .. }));
    h.state_mut().doc.job.width = 20.0;
    h.run();
    click(&mut h, "Datum Centre");
    assert_eq!(h.state().doc.job.datum, Datum::Centre);
    click(&mut h, "OK");
    assert!(matches!(h.state().left, LeftForm::None));
    assert_eq!(h.state().undo.len(), steps + 1, "one step of undo");
    assert_eq!(h.state().doc.job.origin(), [10.0, 5.0]);
    h.state_mut().do_undo();
    assert_eq!(h.state().doc.job.width, 10.0);
    assert_eq!(h.state().doc.job.datum, Datum::BottomLeft);
    h.state_mut().do_redo();
    assert_eq!(h.state().doc.job.width, 20.0);
}

#[test]
fn job_setup_opens_even_if_the_left_panel_was_hidden() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().left_open = false;
    h.run();
    h.state_mut().open_job_setup();
    h.run();
    assert!(h.state().left_open);
    h.get_by_label("OK");
}

#[test]
fn shrinking_the_job_says_when_shapes_end_up_outside() {
    let mut h = job_with_square([8.0, 8.0]);
    h.state_mut().open_job_setup();
    h.state_mut().doc.job.width = 4.0;
    h.run();
    click(&mut h, "OK");
    assert!(h.state().status.contains("outside the job"), "{}", h.state().status);
}

#[test]
fn positions_are_shown_and_typed_from_the_chosen_origin() {
    let mut h = job_with_square([8.0, 8.0]);
    h.state_mut().doc.job.datum = Datum::Centre;
    h.run();
    click(&mut h, "Move");
    // The square is at 8,8 on the sheet: 3,3 from the middle of a 10 wide job.
    assert!(h.get_all_by_value("3.0").count() >= 2, "both fields show 3");
    let LeftForm::Xform(f) = &h.state().left else { panic!("the move form is open") };
    assert_eq!((f.dx, f.dy), (8.0, 8.0), "it is still kept as a place on the sheet");
    h.get_all_by_value("3.0").next().unwrap().focus();
    h.run();
    h.get_all_by_value("3.0").next().unwrap().type_text("1");
    h.run();
    let LeftForm::Xform(f) = &h.state().left else { panic!("the move form is open") };
    // A box reached is all chosen, so "1" replaced "3.0": 1 from the origin, which is 6 on the sheet.
    assert!((f.dx - 6.0).abs() < 1e-9, "typed value counts from the origin: {}", f.dx);
    assert_eq!(f.dy, 8.0);
}

#[test]
fn a_line_drawn_from_a_corner_starts_exactly_on_it() {
    let mut h = job_with_square([3.3, 3.3]);
    h.state_mut().view2d.snap = false;
    h.state_mut().selected.clear();
    h.run();
    click(&mut h, "Draw circle");
    // Press a few pixels off the square's corner.
    let at = h.state().to_screen([2.3, 2.3]) + vec2(3.0, -3.0);
    let to = at + vec2(120.0, -40.0);
    drag(&mut h, at, to);
    let LeftForm::Draw(f) = &h.state().left else { panic!("the form stays open") };
    assert_eq!(h.state().doc.vectors.len(), 2);
    let _ = f;
    let v = h.state().doc.vectors.last().unwrap();
    // A circle is drawn from its centre, which landed on the corner.
    let (c, _) = crate::geom::as_circle(&v.paths[0]).unwrap();
    assert!((c[0] - 2.3).abs() < 1e-3 && (c[1] - 2.3).abs() < 1e-3, "{c:?}");
}

#[test]
fn a_shape_dragged_by_its_corner_lands_on_another_shapes_corner() {
    let mut h = job_with_square([3.3, 3.3]);
    h.state_mut().view2d.snap = false;
    let other = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([7.7, 7.7], 1.0, 1.0, 0.0))], Prim::Free);
    let _ = other;
    let sel = h.state().selected.clone();
    h.state_mut().handles_on = Some(sel);
    h.run();
    let from = h.state().to_screen([4.3, 4.3]) + vec2(-2.0, 2.0);
    let to = h.state().to_screen([7.2, 7.2]) + vec2(3.0, -3.0);
    drag(&mut h, from, to);
    let (_, hi) = crate::geom::bbox(&h.state().doc.vectors[0].paths).unwrap();
    assert!((hi[0] - 7.2).abs() < 1e-3 && (hi[1] - 7.2).abs() < 1e-3, "{hi:?}");
}

#[test]
fn guides_come_out_of_the_rulers_and_go_back_in() {
    let mut h = job_with_square([3.3, 3.3]);
    h.state_mut().view2d.snap = false;
    h.state_mut().selected.clear();
    h.run();
    let steps = h.state().undo.len();
    let at = h.state().to_screen([7.0, 7.0]);
    let ruler = egui::pos2(at.x, h.state().view_rect.top() - 10.0);
    drag(&mut h, ruler, at);
    assert_eq!(h.state().doc.guides.len(), 1);
    let g = h.state().doc.guides[0];
    assert!(!g.vertical, "pulled down from the top ruler it runs across");
    assert!((g.at - 7.0).abs() < 0.03, "{g:?}");
    assert_eq!(h.state().undo.len(), steps + 1);
    // Picked up again, moved.
    let on = h.state().to_screen([8.5, g.at]);
    let to = h.state().to_screen([8.5, 8.0]);
    drag(&mut h, on, to);
    assert_eq!(h.state().doc.guides.len(), 1);
    assert!((h.state().doc.guides[0].at - 8.0).abs() < 0.03);
    // Dropped back on the ruler, gone; undo brings it back.
    let on = h.state().to_screen([8.5, 8.0]);
    let off = egui::pos2(on.x, h.state().view_rect.top() - 10.0);
    drag(&mut h, on, off);
    assert!(h.state().doc.guides.is_empty());
    h.state_mut().do_undo();
    assert_eq!(h.state().doc.guides.len(), 1);
}

#[test]
fn the_side_ruler_gives_an_upright_guide_and_the_toolbar_switch_works() {
    let mut h = job_with_square([3.3, 3.3]);
    h.state_mut().view2d.snap = false;
    h.run();
    let at = h.state().to_screen([7.0, 6.0]);
    let ruler = egui::pos2(h.state().view_rect.left() - 10.0, at.y);
    drag(&mut h, ruler, at);
    assert!(h.state().doc.guides[0].vertical);
    assert!(h.state().view2d.snap_shapes);
    click(&mut h, "Snap to shapes");
    assert!(!h.state().view2d.snap_shapes);
}

#[test]
fn left_to_right_takes_only_what_is_wholly_inside() {
    let (mut h, square, _) = box_setup();
    box_drag(&mut h, [3.5, 3.5], [5.0, 7.0]);
    assert!(h.state().selected.is_empty(), "half of the square is outside the box");
    box_drag(&mut h, [3.5, 3.5], [6.5, 7.0]);
    assert_eq!(h.state().selected, vec![square]);
}

#[test]
fn right_to_left_also_takes_what_it_touches() {
    let (mut h, square, _) = box_setup();
    box_drag(&mut h, [5.0, 7.0], [3.5, 3.5]);
    assert_eq!(h.state().selected, vec![square], "the box only reaches part of the square");
}

#[test]
fn only_left_and_right_decide_not_up_and_down() {
    let (mut h, square, _) = box_setup();
    box_drag(&mut h, [5.0, 3.5], [3.5, 7.0]);
    assert_eq!(h.state().selected, vec![square], "right to left, going up");
    box_drag(&mut h, [3.5, 7.0], [5.0, 3.5]);
    assert!(h.state().selected.is_empty(), "left to right, going down");
}

#[test]
fn a_line_passing_through_the_box_counts_as_touching_with_its_ends_outside() {
    let (mut h, _, line) = box_setup();
    box_drag(&mut h, [6.0, 8.5], [5.0, 7.5]);
    assert_eq!(h.state().selected, vec![line]);
    box_drag(&mut h, [5.0, 8.5], [6.0, 7.5]);
    assert!(h.state().selected.is_empty(), "left to right, the line isn't inside");
}

#[test]
fn a_box_from_inside_a_shape_selects_what_is_within_and_leaves_the_outer_shape_alone() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().view2d.snap = false;
    h.state_mut().selected.clear();
    let panel = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([5.0, 5.0], 8.0, 8.0, 0.0))], Prim::Free);
    let hole = h.state().doc.vectors[0].id;
    h.run();
    let before = crate::geom::bbox(&h.state().doc.vectors[1].paths).unwrap();
    // Starting inside the panel, in both directions, with its outline out of reach.
    box_drag(&mut h, [7.0, 7.0], [3.5, 3.5]);
    assert_eq!(h.state().selected, vec![hole]);
    assert_eq!(crate::geom::bbox(&h.state().doc.vectors[1].paths).unwrap(), before, "the panel didn't move");
    assert!(!h.state().selected.contains(&panel));
    h.state_mut().selected.clear();
    h.run();
    box_drag(&mut h, [3.5, 3.5], [7.0, 7.0]);
    assert_eq!(h.state().selected, vec![hole]);
    // A click inside it still selects it, and once its handles show it can be dragged from inside.
    h.state_mut().selected = vec![panel];
    h.state_mut().handles_on = Some(vec![panel]);
    h.run();
    box_drag(&mut h, [2.0, 2.0], [2.5, 2.0]);
    let after = crate::geom::bbox(&h.state().doc.vectors[1].paths).unwrap();
    assert!((after.0[0] - before.0[0] - 0.5).abs() < 0.05, "{after:?}");
}

#[test]
fn locked_and_hidden_layers_stay_out_and_shift_adds_without_repeating() {
    let (mut h, square, line) = box_setup();
    box_drag(&mut h, [3.5, 3.5], [6.5, 6.5]);
    assert_eq!(h.state().selected, vec![square]);
    h.state_mut().doc.layers[0].locked = true;
    h.state_mut().selected.clear();
    h.run();
    box_drag(&mut h, [0.5, 0.5], [9.5, 9.5]);
    assert!(h.state().selected.is_empty(), "locked");
    h.state_mut().doc.layers[0].locked = false;
    h.state_mut().doc.layers[0].visible = false;
    h.run();
    box_drag(&mut h, [9.5, 9.5], [0.5, 0.5]);
    assert!(h.state().selected.is_empty(), "hidden");
    h.state_mut().doc.layers[0].visible = true;
    h.state_mut().selected = vec![square];
    h.run();
    let (a, b) = (h.state().to_screen([3.5, 3.5]), h.state().to_screen([6.5, 6.5]));
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
    h.run();
    drag(&mut h, a, b);
    assert_eq!(h.state().selected, vec![square], "already selected: not listed twice");
    // Shift keeps what was selected while adding more.
    box_drag(&mut h, [0.5, 7.5], [9.5, 8.5]);
    assert_eq!(h.state().selected, vec![square, line]);
}

#[test]
fn clicking_a_tool_with_its_kind_of_shape_selected_edits_it() {
    let text = Prim::Text { at: [2.0, 2.0], height: 0.8, text: "Ab".into(), style: Default::default() };
    let cases = [
        ("Draw circle", Prim::Circle { c: [3.0, 4.0], r: 1.5 }, "Edit Circle"),
        ("Draw ellipse", Prim::Ellipse { c: [3.0, 4.0], rx: 2.0, ry: 1.0 }, "Edit Ellipse"),
        ("Draw rectangle", Prim::Rect { c: [3.0, 4.0], w: 3.0, h: 2.0, corner: 0.25 }, "Edit Rectangle"),
        ("Draw polygon", Prim::Polygon { c: [3.0, 4.0], r: 1.5, sides: 5 }, "Edit Polygon"),
        ("Draw star", Prim::Star { c: [3.0, 4.0], outer: 1.5, inner: 0.5, points: 7 }, "Edit Star"),
        ("Draw arc", Prim::Arc { c: [3.0, 4.0], r: 1.5, start: 10.0, sweep: 90.0 }, "Edit Arc"),
        ("Draw spiral", Prim::Spiral { c: [3.0, 4.0], r: 1.5, turns: 2.0 }, "Edit Spiral"),
        ("Draw text", text, "Edit Text"),
    ];
    for (tool, prim, _title) in cases {
        let (mut h, id) = job_with_shape(prim.clone());
        let steps = h.state().undo.len();
        click(&mut h, tool);
        {
            let a = h.state();
            let LeftForm::Draw(f) = &a.left else { panic!("{tool}: the form is open") };
            assert_eq!(f.editing, Some(id), "{tool}");
            assert_eq!(f.prim().as_ref().map(|p| format!("{p:?}")), Some(format!("{prim:?}")), "{tool}: the form shows the shape");
            assert_eq!(a.selected, vec![id], "{tool}: it stays selected");
        }
        // A change goes to the same shape, in one step of undo.
        if let LeftForm::Draw(f) = &mut h.state_mut().left {
            f.c = [6.0, 6.0];
        }
        h.run();
        click(&mut h, "Apply");
        let a = h.state();
        assert_eq!(a.doc.vectors.len(), 1, "{tool}: no second shape");
        assert_eq!(a.doc.vectors[0].id, id);
        assert_eq!(a.undo.len(), steps + 1, "{tool}");
        let moved = a.doc.vectors[0].prim.paths();
        assert_eq!(a.doc.vectors[0].paths, moved, "{tool}");
        assert_ne!(format!("{:?}", a.doc.vectors[0].prim), format!("{prim:?}"), "{tool}: it changed");
        h.state_mut().do_undo();
        assert_eq!(format!("{:?}", h.state().doc.vectors[0].prim), format!("{prim:?}"), "{tool}");
    }
}

#[test]
fn the_form_says_when_it_is_editing() {
    let (mut h, _) = job_with_shape(Prim::Circle { c: [3.0, 4.0], r: 1.5 });
    click(&mut h, "Draw circle");
    h.get_by_label("Changes go to the selected shape. Draw on the sheet for a new one.");
    let (mut h, _) = job_with_shape(Prim::Circle { c: [3.0, 4.0], r: 1.5 });
    h.state_mut().selected.clear();
    h.run();
    click(&mut h, "Draw circle");
    h.get_by_label("Shift-click a shape to change it here.");
}

#[test]
fn another_kind_or_several_shapes_still_make_a_new_one() {
    let (mut h, _) = job_with_shape(Prim::Circle { c: [3.0, 4.0], r: 1.5 });
    click(&mut h, "Draw rectangle");
    let LeftForm::Draw(f) = &h.state().left else { panic!("the form is open") };
    assert_eq!(f.editing, None);
    assert!(h.state().selected.is_empty());
    click(&mut h, "Apply");
    assert_eq!(h.state().doc.vectors.len(), 2);

    let (mut h, a) = job_with_shape(Prim::Circle { c: [3.0, 4.0], r: 1.5 });
    let circle = Prim::Circle { c: [7.0, 7.0], r: 1.0 };
    let b = h.state_mut().doc.add_vector(circle.paths(), circle);
    h.state_mut().selected = vec![a, b];
    h.run();
    click(&mut h, "Draw circle");
    let LeftForm::Draw(f) = &h.state().left else { panic!("the form is open") };
    assert_eq!(f.editing, None, "which one would it be?");
}

#[test]
fn shapes_that_forgot_what_they_were_are_recognised_by_their_form() {
    use crate::geom::{circle, ellipse, rect, Path};
    for (tool, paths) in [
        ("Draw circle", Path::closed(circle([3.0, 4.0], 1.5))),
        ("Draw ellipse", Path::closed(ellipse([3.0, 4.0], 2.0, 1.0))),
        ("Draw rectangle", Path::closed(rect([3.0, 4.0], 3.0, 2.0, 0.0))),
    ] {
        let mut h = harness();
        click(&mut h, "Start a new project");
        click(&mut h, "OK");
        let id = h.state_mut().doc.add_vector(vec![paths], Prim::Free);
        h.state_mut().selected = vec![id];
        h.run();
        click(&mut h, tool);
        let LeftForm::Draw(f) = &h.state().left else { panic!("{tool}: the form is open") };
        assert_eq!(f.editing, Some(id), "{tool}");
        assert!((f.c[0] - 3.0).abs() < 1e-6 && (f.c[1] - 4.0).abs() < 1e-6, "{tool}: {:?}", f.c);
        match tool {
            "Draw circle" => assert!((f.r - 1.5).abs() < 1e-6),
            "Draw ellipse" => assert!((f.rx - 2.0).abs() < 1e-6 && (f.ry - 1.0).abs() < 1e-6),
            _ => assert!((f.w - 3.0).abs() < 1e-6 && (f.h - 2.0).abs() < 1e-6),
        }
    }
}

#[test]
fn a_shape_moved_keeps_its_place_in_the_form_and_a_reshaped_one_is_not_trusted() {
    let (mut h, _) = job_with_shape(Prim::Circle { c: [3.0, 4.0], r: 1.5 });
    h.state_mut().translate_selected(1.0, 1.0);
    h.run();
    click(&mut h, "Draw circle");
    let LeftForm::Draw(f) = &h.state().left else { panic!("the form is open") };
    assert!((f.c[0] - 4.0).abs() < 1e-6 && (f.c[1] - 5.0).abs() < 1e-6, "{:?}", f.c);

    // A star dragged out of shape can't be rebuilt from its old numbers.
    let (mut h, id) = job_with_shape(Prim::Star { c: [3.0, 4.0], outer: 1.5, inner: 0.5, points: 7 });
    h.state_mut().doc.vectors[0].paths[0].pts[0][0] += 0.7;
    h.run();
    click(&mut h, "Draw star");
    let LeftForm::Draw(f) = &h.state().left else { panic!("the form is open") };
    assert_eq!(f.editing, None);
    let _ = id;
}

#[test]
fn a_rule_on_the_shape_is_explained_when_it_wins() {
    use crate::ui::drawing::constraints::{DimMode, Elem};
    let (mut h, id) = job_with_shape(Prim::Circle { c: [5.0, 5.0], r: 1.0 });
    assert!(h.state_mut().make_dimension(&[Elem::Round { v: id }], DimMode::Smart), "the size is fixed by a dimension");
    h.run();
    click(&mut h, "Draw circle");
    if let LeftForm::Draw(f) = &mut h.state_mut().left {
        f.r = 2.0;
    }
    h.run();
    click(&mut h, "Apply");
    let a = h.state();
    let (_, r) = crate::geom::as_circle(&a.doc.vectors[0].paths[0]).unwrap();
    assert!((r - 1.0).abs() < 1e-3, "the rule holds: {r}");
    assert!(a.status.contains("A rule on this shape"), "{}", a.status);
    let LeftForm::Draw(f) = &a.left else { panic!("the form is open") };
    assert!((f.r - 1.0).abs() < 1e-3, "the form shows what is really there: {}", f.r);
}

#[test]
fn a_rule_already_there_or_already_true_is_refused_with_the_reason() {
    use crate::ui::drawing::constraints::{Elem, Kind};
    let (mut h, id) = sketch_rect();
    let seg = |seg| Elem::Seg { v: id, path: 0, seg };
    // Asking for what squaring up the rectangle includes simply succeeds, once.
    assert!(h.state_mut().add_constraint(Kind::Horizontal, vec![seg(0)]));
    let count = h.state().doc.constraints.len();
    let steps = h.state().undo.len();
    assert!(!h.state_mut().add_constraint(Kind::Horizontal, vec![seg(0)]));
    assert!(h.state().rules.note.as_deref().unwrap().contains("already there"));
    // Opposite sides of a rectangle are parallel already.
    assert!(!h.state_mut().add_constraint(Kind::Parallel, vec![seg(0), seg(2)]));
    assert!(h.state().rules.note.as_deref().unwrap().contains("already make this true"), "{:?}", h.state().rules.note);
    assert_eq!(h.state().doc.constraints.len(), count);
    assert_eq!(h.state().undo.len(), steps, "a refusal leaves nothing to undo");
    // And its sides meet at right angles without being told.
    assert!(!h.state_mut().add_constraint(Kind::Perpendicular, vec![seg(0), seg(1)]));
}

#[test]
fn a_second_dimension_that_follows_from_the_first_is_refused() {
    use crate::ui::drawing::constraints::{DimMode, Elem};
    let (mut h, id) = sketch_rect();
    let seg = |seg| Elem::Seg { v: id, path: 0, seg };
    assert!(h.state_mut().make_dimension(&[seg(0)], DimMode::Smart));
    h.state_mut().dim.edit = None;
    assert!(!h.state_mut().make_dimension(&[seg(2)], DimMode::Smart), "the opposite side can't differ");
    // A different direction is real information.
    assert!(h.state_mut().make_dimension(&[seg(1)], DimMode::Smart));
}

#[test]
fn a_rule_that_would_crush_a_line_is_refused() {
    use crate::ui::drawing::constraints::{Elem, Kind};
    let (mut h, _) = sketch_rect();
    let line = h.state_mut().doc.add_vector(vec![crate::geom::Path::open(vec![[1.0, 8.0], [5.0, 8.5]])], Prim::Free);
    let seg = Elem::Seg { v: line, path: 0, seg: 0 };
    assert!(h.state_mut().add_constraint(Kind::Horizontal, vec![seg]));
    assert!(!h.state_mut().add_constraint(Kind::Vertical, vec![seg]), "level and upright at once leaves no line");
    assert!(h.state().rules.note.as_deref().unwrap().contains("shrink"), "{:?}", h.state().rules.note);
    let pts = &h.state().doc.vectors.iter().find(|v| v.id == line).unwrap().paths[0].pts;
    assert!((pts[0][0] - pts[1][0]).abs() > 3.0, "the line is untouched: {pts:?}");
}

#[test]
fn a_dimension_keeps_a_rectangle_square_even_when_it_forgot_it_was_one() {
    use crate::ui::drawing::constraints::{DimMode, Elem};
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let id = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([5.0, 5.0], 4.0, 2.0, 0.0))], Prim::Free);
    assert!(h.state_mut().make_dimension(&[Elem::Seg { v: id, path: 0, seg: 0 }], DimMode::Smart));
    h.state_mut().dim.edit = None;
    let last = h.state().doc.constraints.len() - 1;
    assert!(h.state_mut().set_dimension(last, 6.0));
    h.run();
    assert!(is_square(h.state(), id));
    let (lo, hi) = crate::geom::bbox(&h.state().doc.vectors[0].paths).unwrap();
    assert!((hi[0] - lo[0] - 6.0).abs() < 1e-3, "{lo:?} {hi:?}");
}

#[test]
fn dragging_a_corner_in_the_rules_form_keeps_the_rectangle_square() {
    let (mut h, id) = sketch_rect();
    click(&mut h, "Drawing constraints");
    let (from, to) = (h.state().to_screen([7.0, 6.0]), h.state().to_screen([8.0, 8.0]));
    let steps = h.state().undo.len();
    drag(&mut h, from, to);
    assert!(is_square(h.state(), id), "{:?}", h.state().doc.vectors[0].paths[0].pts);
    let (_, hi) = crate::geom::bbox(&h.state().doc.vectors[0].paths).unwrap();
    assert!((hi[0] - 8.0).abs() < 0.05 && (hi[1] - 8.0).abs() < 0.05, "{hi:?}");
    assert_eq!(h.state().undo.len(), steps + 1, "one step of undo");
    h.state_mut().do_undo();
    let (_, back) = crate::geom::bbox(&h.state().doc.vectors[0].paths).unwrap();
    assert!((back[0] - 7.0).abs() < 1e-6, "{back:?}");
}

#[test]
fn dragging_a_side_moves_it_and_a_dimension_stops_it() {
    use crate::ui::drawing::constraints::{DimMode, Elem};
    let (mut h, id) = sketch_rect();
    click(&mut h, "Drawing constraints");
    // The right side, by its middle.
    let (from, to) = (h.state().to_screen([7.0, 5.0]), h.state().to_screen([8.0, 5.0]));
    drag(&mut h, from, to);
    let (lo, hi) = crate::geom::bbox(&h.state().doc.vectors[0].paths).unwrap();
    assert!((hi[0] - 8.0).abs() < 0.05 && (lo[0] - 3.0).abs() < 0.05, "{lo:?} {hi:?}");
    assert!(is_square(h.state(), id));
    // With the width set, the same drag moves the whole shape instead of stretching it.
    assert!(h.state_mut().make_dimension(&[Elem::Seg { v: id, path: 0, seg: 0 }], DimMode::Smart));
    h.state_mut().dim.edit = None;
    h.run();
    let (from, to) = (h.state().to_screen([8.0, 5.0]), h.state().to_screen([9.0, 5.0]));
    drag(&mut h, from, to);
    let (lo, hi) = crate::geom::bbox(&h.state().doc.vectors[0].paths).unwrap();
    assert!((hi[0] - lo[0] - 5.0).abs() < 1e-2, "the width holds: {lo:?} {hi:?}");
}

#[test]
fn a_fixed_shape_will_not_be_dragged_and_a_circle_drags_by_centre_or_edge() {
    use crate::ui::drawing::constraints::{Elem, Kind};
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().view2d.snap = false;
    h.state_mut().view2d.snap_shapes = false;
    let prim = Prim::Circle { c: [5.0, 5.0], r: 1.0 };
    let id = h.state_mut().doc.add_vector(prim.paths(), prim);
    h.run();
    click(&mut h, "Drawing constraints");
    // By the edge: the size changes, the centre stays.
    let (from, to) = (h.state().to_screen([6.0, 5.0]), h.state().to_screen([7.0, 5.0]));
    drag(&mut h, from, to);
    let (c, r) = crate::geom::as_circle(&h.state().doc.vectors[0].paths[0]).unwrap();
    assert!((r - 2.0).abs() < 0.05 && (c[0] - 5.0).abs() < 0.01, "{c:?} {r}");
    // By the centre: it moves, at the same size.
    let (from, to) = (h.state().to_screen([5.0, 5.0]), h.state().to_screen([6.0, 6.0]));
    drag(&mut h, from, to);
    let (c, r2) = crate::geom::as_circle(&h.state().doc.vectors[0].paths[0]).unwrap();
    assert!((c[0] - 6.0).abs() < 0.05 && (r2 - r).abs() < 0.01, "{c:?} {r2}");
    // Locked in place, the centre no longer follows.
    assert!(h.state_mut().add_constraint(Kind::Fixed, vec![Elem::Centre { v: id }]));
    h.run();
    let (from, to) = (h.state().to_screen([6.0, 6.0]), h.state().to_screen([8.0, 8.0]));
    drag(&mut h, from, to);
    let (c, _) = crate::geom::as_circle(&h.state().doc.vectors[0].paths[0]).unwrap();
    assert!((c[0] - 6.0).abs() < 0.05, "{c:?}");
}

#[test]
fn a_click_without_moving_still_only_picks_and_leaves_no_undo_step() {
    let (mut h, _) = sketch_rect();
    click(&mut h, "Drawing constraints");
    let steps = h.state().undo.len();
    let at = h.state().to_screen([7.0, 5.0]);
    click_at(&mut h, at);
    assert_eq!(h.state().rules.picks.len(), 1);
    assert_eq!(h.state().undo.len(), steps);
}

#[test]
fn badges_stay_clear_of_dimensions_and_each_other_and_can_be_chosen_and_deleted() {
    use crate::ui::drawing::constraints::{DimMode, Elem, Kind};
    let (mut h, id) = sketch_rect();
    assert!(h.state_mut().make_dimension(&[Elem::Seg { v: id, path: 0, seg: 1 }], DimMode::Smart));
    h.state_mut().dim.edit = None;
    click(&mut h, "Drawing constraints");
    let chips = h.state().rule_chips();
    assert_eq!(chips.len(), 4, "the square corners of the rectangle");
    for (i, (_, a)) in chips.iter().enumerate() {
        for (_, b) in &chips[i + 1..] {
            assert!(!a.intersects(*b), "{a:?} {b:?}");
        }
    }
    let labels: Vec<_> = h.state().doc.constraints.iter().filter(|c| c.kind.has_value()).collect();
    assert_eq!(labels.len(), 1);
    // Click a badge: its rule is chosen, not the shape; Delete takes only the rule.
    let (rule, r) = chips[0];
    let count = h.state().doc.constraints.len();
    click_at(&mut h, r.center());
    assert_eq!(h.state().rules.selected, Some(rule));
    assert!(h.state().rules.picks.is_empty());
    h.key_press(egui::Key::Delete);
    h.run();
    assert_eq!(h.state().doc.constraints.len(), count - 1);
    assert_eq!(h.state().doc.vectors.len(), 1, "the shape stays");
    assert_eq!(h.state().rules.selected, None);
    let _ = Kind::Fixed;
}

#[test]
fn the_form_tells_what_to_do_and_why_a_rule_was_refused() {
    use crate::ui::drawing::constraints::{Elem, Kind};
    let (mut h, id) = sketch_rect();
    click(&mut h, "Drawing constraints");
    h.get_by_label("Click things on the sheet, or drag them to see what can still move. The rules that fit stay lit.");
    assert!(h.state_mut().add_constraint(Kind::Horizontal, vec![Elem::Seg { v: id, path: 0, seg: 0 }]));
    assert!(!h.state_mut().add_constraint(Kind::Horizontal, vec![Elem::Seg { v: id, path: 0, seg: 0 }]));
    h.run();
    h.get_by_label("This horizontal rule is already there.");
    // Moving on clears it.
    let empty = h.state().to_screen([0.5, 9.5]);
    click_at(&mut h, empty);
    assert!(h.state().rules.note.is_none());
}

#[test]
fn the_arrow_keys_move_the_selection_further_with_modifiers() {
    use egui::{Key, Modifiers};
    let mut h = job_with_square([5.0, 5.0]);
    let x = square_left(&h);
    let top = |h: &Harness<'static, App>| h.state().doc.vectors[0].paths[0].pts.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
    let y = top(&h);
    h.key_press(Key::ArrowRight);
    h.run();
    assert!((square_left(&h) - x - 0.05).abs() < 1e-9, "one step");
    h.key_press_modifiers(Modifiers::SHIFT, Key::ArrowRight);
    h.run();
    assert!((square_left(&h) - x - 0.55).abs() < 1e-9, "ten steps");
    h.key_press_modifiers(Modifiers::COMMAND, Key::ArrowLeft);
    h.run();
    assert!((square_left(&h) - x + 4.45).abs() < 1e-9, "a hundred steps");
    h.key_press_modifiers(Modifiers::ALT, Key::ArrowRight);
    h.run();
    assert!((square_left(&h) - x + 4.445).abs() < 1e-9, "a tenth of a step");
    h.key_press(Key::ArrowUp);
    h.run();
    assert!((top(&h) - y - 0.05).abs() < 1e-9);
    h.key_press(Key::ArrowDown);
    h.key_press(Key::ArrowDown);
    h.run();
    assert!((top(&h) - y + 0.05).abs() < 1e-9);
}

#[test]
fn ctrl_and_shift_with_an_arrow_move_a_fixed_distance() {
    use egui::{Key, Modifiers};
    let both = Modifiers::COMMAND | Modifiers::SHIFT;
    let mut h = job_with_square([5.0, 5.0]);
    let x = square_left(&h);
    h.key_press_modifiers(both, Key::ArrowRight);
    h.run();
    assert!((square_left(&h) - x - 0.125).abs() < 1e-9, "in inches");
    h.state_mut().doc.set_units(Units::Mm);
    h.run();
    let x = square_left(&h);
    h.key_press_modifiers(both, Key::ArrowRight);
    h.run();
    assert!((square_left(&h) - x - 0.1).abs() < 1e-9, "in millimetres");
}

#[test]
fn an_arrow_step_is_a_round_number_in_millimetres() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().doc.set_units(Units::Mm);
    h.run();
    let x = square_left(&h);
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert!((square_left(&h) - x - 1.0).abs() < 1e-9);
}

#[test]
fn arrows_need_a_selection_and_leave_typing_alone() {
    let mut h = job_with_square([5.0, 5.0]);
    let x = square_left(&h);
    h.state_mut().selected.clear();
    h.run();
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert_eq!(square_left(&h), x);
    assert!(h.state().undo.is_empty() || h.state().undo.len() == 1 && !h.state().nudging);
    // With the cursor in a number box the arrow belongs to the box.
    let id = h.state().doc.vectors[0].id;
    h.state_mut().selected = vec![id];
    h.state_mut().start_xform(Xform::Move);
    h.run();
    h.get_all_by_role(egui::accesskit::Role::TextInput).next().unwrap().click();
    h.run();
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert_eq!(square_left(&h), x);
}

#[test]
fn the_grid_and_the_snap_count_from_the_moved_zero() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().doc.job.set_origin([3.137, 2.271]);
    h.state_mut().view2d.snap = true;
    h.state_mut().view2d.snap_shapes = false;
    h.state_mut().shown.guides = false;
    h.run();
    let step = h.state().grid_steps().0;
    let got = h.state().snapped([6.0, 7.0]);
    for (value, zero) in [(got[0], 3.137), (got[1], 2.271)] {
        let lines = (value - zero) / step;
        assert!((lines - lines.round()).abs() < 1e-9, "{value} is {lines} steps from the zero");
    }
    // Back in the corner, as it always was.
    h.state_mut().doc.job.set_origin([0.0, 0.0]);
    let got = h.state().snapped([6.0, 7.0]);
    assert!((got[0] / step - (got[0] / step).round()).abs() < 1e-9);
}

#[test]
fn g_groups_and_u_ungroups_from_the_keyboard() {
    use egui::{Key, Modifiers};
    let mut h = job_with_square([5.0, 5.0]);
    let c = [2.0, 2.0];
    let other = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle(c, 0.5))], Prim::Circle { c, r: 0.5 });
    let first = h.state().doc.vectors[0].id;
    h.state_mut().selected = vec![first, other];
    h.run();
    h.key_press(Key::G);
    h.run();
    assert_eq!(h.state().doc.vectors.len(), 1);
    assert!(h.state().doc.vectors[0].is_group());
    // Clicking any shape in it takes the whole group, which moves as one.
    h.key_press(Key::ArrowRight);
    h.run();
    h.key_press(Key::U);
    h.run();
    assert_eq!(h.state().doc.vectors.len(), 2);
    let circle = h.state().doc.vectors.iter().find(|v| v.id == other).unwrap().prim.clone();
    let Prim::Circle { c: moved, .. } = circle else { panic!("{circle:?}") };
    assert!((moved[0] - 2.05).abs() < 1e-9, "{moved:?}");
    // With Shift it takes every level.
    h.key_press(Key::G);
    h.run();
    let inner = h.state().selected[0];
    let extra = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle([8.0, 8.0], 0.5))], Prim::Free);
    h.state_mut().selected = vec![inner, extra];
    h.run();
    h.key_press(Key::G);
    h.run();
    h.key_press_modifiers(Modifiers::SHIFT, Key::U);
    h.run();
    assert_eq!(h.state().doc.vectors.len(), 3);
    assert!(h.state().doc.vectors.iter().all(|v| !v.is_group()));
}

#[test]
fn edit_objects_has_buttons_to_group_and_ungroup() {
    let mut h = job_with_square([5.0, 5.0]);
    use egui_kittest::kittest::NodeT;
    let enabled = |h: &Harness<'static, App>, label: &str| !h.get_by_label(label).accesskit_node().is_disabled();
    h.state_mut().selected.clear();
    h.run();
    assert!(!enabled(&h, "Group") && !enabled(&h, "Ungroup") && !enabled(&h, "Ungroup All"), "nothing to do yet");
    let c = [2.0, 2.0];
    let (first, other) = (
        h.state().doc.vectors[0].id,
        h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle(c, 0.5))], Prim::Circle { c, r: 0.5 }),
    );
    h.state_mut().selected = vec![first, other];
    h.run();
    assert!(enabled(&h, "Group"));
    click(&mut h, "Group");
    assert!(h.state().doc.vectors[0].is_group());
    assert!(!enabled(&h, "Group"), "one group selected: nothing to group it with");
    assert!(enabled(&h, "Ungroup") && enabled(&h, "Ungroup All"));
    click(&mut h, "Ungroup");
    assert_eq!(h.state().doc.vectors.len(), 2);
    click(&mut h, "Group");
    let inner = h.state().selected[0];
    let extra = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle([8.0, 8.0], 0.5))], Prim::Free);
    h.state_mut().selected = vec![inner, extra];
    h.run();
    click(&mut h, "Group");
    click(&mut h, "Ungroup All");
    assert_eq!(h.state().doc.vectors.len(), 3, "every level");
    assert!(h.state().doc.vectors.iter().all(|v| !v.is_group()));
}

#[test]
fn a_piece_keeps_each_shape_selectable_alone_but_moves_together() {
    let (mut h, outline, hole, beside) = sheet_with_a_piece();
    assert_eq!(h.state().doc.vectors.len(), 3, "still separate shapes");
    // Clicking the hole takes the hole alone, as a toolpath needs.
    h.state_mut().selected.clear();
    h.run();
    let at = h.state().to_screen([3.25, 3.0]);
    click_at(&mut h, at);
    assert_eq!(h.state().selected, [hole]);
    // Moving it brings the rest of the piece, and nothing else.
    let (o, b, s) = (left_of(&h, outline), left_of(&h, hole), left_of(&h, beside));
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert!((left_of(&h, outline) - o - 0.05).abs() < 1e-9 && (left_of(&h, hole) - b - 0.05).abs() < 1e-9);
    assert_eq!(left_of(&h, beside), s);
    assert_eq!(h.state().selected, [hole], "still only the hole selected");
    // Its own circle goes along as a circle.
    let v = h.state().doc.vectors.iter().find(|v| v.id == hole).unwrap();
    assert!(matches!(v.prim, Prim::Circle { c, .. } if (c[0] - 3.05).abs() < 1e-9));
}

#[test]
fn a_shape_can_be_adjusted_alone_in_its_piece() {
    let (mut h, outline, hole, _) = sheet_with_a_piece();
    h.state_mut().selected = vec![hole];
    h.run();
    click(&mut h, "Adjust Alone");
    let (o, b) = (left_of(&h, outline), left_of(&h, hole));
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert_eq!(left_of(&h, outline), o, "the rest stays where it is");
    assert!((left_of(&h, hole) - b - 0.05).abs() < 1e-9);
    click(&mut h, "Adjust Alone");
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert!((left_of(&h, outline) - o - 0.05).abs() < 1e-9, "linked again");
    // Its size only ever changes for what's selected.
    let width = |h: &Harness<'static, App>, id| {
        let (lo, hi) = crate::geom::bbox(&h.state().doc.vectors.iter().find(|v| v.id == id).unwrap().paths).unwrap();
        hi[0] - lo[0]
    };
    let before = width(&h, outline);
    h.state_mut().resize_each(Some(1.0), None, None, Datum::Centre, false);
    h.run();
    assert!((width(&h, hole) - 1.0).abs() < 1e-6);
    assert_eq!(width(&h, outline), before);
}

#[test]
fn a_piece_can_be_selected_whole_and_released() {
    let (mut h, outline, hole, beside) = sheet_with_a_piece();
    h.state_mut().selected = vec![hole];
    h.run();
    click(&mut h, "Select Piece");
    let mut got = h.state().selected.clone();
    got.sort_unstable();
    let mut want = vec![outline, hole];
    want.sort_unstable();
    assert_eq!(got, want);
    click(&mut h, "Release Piece");
    assert!(h.state().doc.vectors.iter().all(|v| v.piece.is_none()));
    h.state_mut().selected = vec![hole];
    h.run();
    let o = left_of(&h, outline);
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert_eq!(left_of(&h, outline), o, "no longer linked");
    let _ = beside;
}

#[test]
fn a_group_becomes_a_piece_of_its_own_shapes_with_their_kinds() {
    let mut h = job_with_square([3.0, 3.0]);
    let outline = h.state().doc.vectors[0].id;
    let c = [3.0, 3.0];
    let hole = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle(c, 0.25))], Prim::Circle { c, r: 0.25 });
    h.state_mut().selected = vec![outline, hole];
    h.run();
    click(&mut h, "Group");
    assert_eq!(h.state().doc.vectors.len(), 1);
    click(&mut h, "Make Piece");
    assert_eq!(h.state().doc.vectors.len(), 2);
    let piece = h.state().doc.vectors[0].piece;
    assert!(piece.is_some() && h.state().doc.vectors.iter().all(|v| v.piece == piece && !v.is_group()));
    assert!(matches!(h.state().doc.vectors.iter().find(|v| v.id == hole).unwrap().prim, Prim::Circle { .. }));
}

#[test]
fn a_whole_piece_copied_is_a_new_piece_and_part_of_one_stays_in_it() {
    let (mut h, outline, hole, _) = sheet_with_a_piece();
    h.state_mut().selected = vec![outline, hole];
    h.state_mut().copy_selected();
    h.state_mut().paste();
    h.run();
    let copies = h.state().selected.clone();
    let piece_of = |h: &Harness<'static, App>, id: u64| h.state().doc.vectors.iter().find(|v| v.id == id).unwrap().piece;
    assert_eq!(copies.len(), 2);
    assert_eq!(piece_of(&h, copies[0]), piece_of(&h, copies[1]));
    assert!(piece_of(&h, copies[0]).is_some());
    assert_ne!(piece_of(&h, copies[0]), piece_of(&h, outline), "moves on its own");
    // Another hole copied within the piece belongs to it.
    h.state_mut().selected = vec![hole];
    h.state_mut().copy_selected();
    h.state_mut().paste();
    h.run();
    let extra = h.state().selected[0];
    assert_eq!(piece_of(&h, extra), piece_of(&h, outline));
}

#[test]
fn a_click_on_one_of_several_selected_shapes_keeps_them_all() {
    let mut h = job_with_square([5.0, 5.0]);
    let first = h.state().doc.vectors[0].id;
    let second = {
        let a = h.state_mut();
        let mut copy = a.doc.vectors[0].clone();
        copy.id = a.doc.new_id();
        let far = a.doc.job.width / 4.0;
        copy.paths.iter_mut().flat_map(|p| p.pts.iter_mut()).for_each(|p| p[1] -= far);
        let id = copy.id;
        a.doc.vectors.push(copy);
        a.selected = vec![first, id];
        id
    };
    h.run();
    let edge = {
        let (lo, hi) = crate::geom::bbox(&h.state().doc.vectors[0].paths).unwrap();
        h.state().to_screen([hi[0], (lo[1] + hi[1]) / 2.0])
    };
    click_at(&mut h, edge);
    assert_eq!(h.state().selected, [first, second]);
    assert_eq!(h.state().handle_rects().len(), 8);
}

#[test]
fn the_select_tool_mirrors_and_turns_from_the_keyboard() {
    let mut h = job_with_square([5.0, 5.0]);
    let shape = |h: &Harness<'static, App>| crate::geom::bbox(&h.state().doc.vectors[0].paths).unwrap();
    let first = |h: &Harness<'static, App>| h.state().doc.vectors[0].paths[0].pts[0];
    let (lo, hi) = shape(&h);
    let (w, size) = (h.state().doc.job.width, hi[0] - lo[0]);
    let start = first(&h);

    // About its own middle: it stays where it is, with its points swapped over.
    h.key_press(egui::Key::H);
    h.run();
    assert!((first(&h)[0] - (lo[0] + hi[0] - start[0])).abs() < 1e-9 && (first(&h)[1] - start[1]).abs() < 1e-9);
    assert!((shape(&h).0[0] - lo[0]).abs() < 1e-9);
    h.key_press(egui::Key::H);
    h.run();
    h.key_press(egui::Key::V);
    h.run();
    assert!((first(&h)[1] - (lo[1] + hi[1] - start[1])).abs() < 1e-9 && (first(&h)[0] - start[0]).abs() < 1e-9);
    h.key_press(egui::Key::V);
    h.run();

    // Shift: about the job's middle.
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::H);
    h.run();
    assert!((shape(&h).0[0] - (w - hi[0])).abs() < 1e-9);
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::H);
    h.run();

    // Ctrl: a copy, which ends up selected. Ctrl+V doesn't mirror.
    let original = h.state().doc.vectors[0].id;
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::H);
    h.run();
    assert_eq!(h.state().doc.vectors.len(), 2);
    assert!(!h.state().selected.contains(&original));
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::V);
    h.run();
    assert_eq!(h.state().doc.vectors.len(), 2, "Ctrl+V doesn't make a mirrored copy");
    h.state_mut().doc.vectors.truncate(1);
    h.state_mut().selected = vec![original];
    h.run();

    // 9 anticlockwise and 0 clockwise, by 45 degrees about the middle.
    h.key_press(egui::Key::Num9);
    h.run();
    let (a, b) = shape(&h);
    assert!((b[0] - a[0] - size * 2f64.sqrt()).abs() < 1e-6);
    assert!(((a[0] + b[0]) - (lo[0] + hi[0])).abs() < 1e-6);
    let turned = first(&h);
    let (x, y) = (start[0] - (lo[0] + hi[0]) / 2.0, start[1] - (lo[1] + hi[1]) / 2.0);
    let k = std::f64::consts::FRAC_1_SQRT_2;
    assert!((turned[0] - ((lo[0] + hi[0]) / 2.0 + (x - y) * k)).abs() < 1e-6, "anticlockwise");
    h.key_press(egui::Key::Num0);
    h.run();
    assert!((first(&h)[0] - start[0]).abs() < 1e-6 && (first(&h)[1] - start[1]).abs() < 1e-6);
}

#[test]
fn escape_drops_the_selection_only_from_the_select_tool() {
    let mut h = job_with_square([5.0, 5.0]);
    let id = h.state().doc.vectors[0].id;
    h.state_mut().selected = vec![id];
    h.state_mut().tool = crate::ui::app::Tool2::Nodes;
    h.run();
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(h.state().tool == crate::ui::app::Tool2::Select);
    assert_eq!(h.state().selected, [id], "it only left the other tool");
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(h.state().selected.is_empty());
}

#[test]
fn clicking_what_is_selected_changes_between_moving_and_resizing() {
    let mut h = job_with_square([5.0, 5.0]);
    let id = h.state().doc.vectors[0].id;
    h.state_mut().selected.clear();
    h.run();
    let edge = {
        let (lo, hi) = crate::geom::bbox(&h.state().doc.vectors[0].paths).unwrap();
        h.state().to_screen([hi[0], (lo[1] + hi[1]) / 2.0])
    };
    click_at(&mut h, edge);
    assert_eq!(h.state().selected, [id]);
    assert!(h.state().handle_rects().is_empty(), "the first click is for moving");
    click_at(&mut h, edge);
    assert_eq!(h.state().selected, [id], "still selected");
    assert_eq!(h.state().handle_rects().len(), 8, "the next shows the handles");
    click_at(&mut h, edge);
    assert!(h.state().handle_rects().is_empty(), "and the next takes them away");
    click_at(&mut h, edge);
    assert_eq!(h.state().handle_rects().len(), 8);
    // Selecting afresh starts again for moving.
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(h.state().handle_rects().is_empty());
    click_at(&mut h, edge);
    let empty = h.state().to_screen([0.2, 0.2]);
    click_at(&mut h, empty);
    assert!(h.state().selected.is_empty());
    click_at(&mut h, edge);
    assert_eq!(h.state().selected, [id]);
    assert!(h.state().handle_rects().is_empty(), "what was on before doesn't come back");
}

#[test]
fn a_turned_square_can_be_resized_by_its_handles() {
    // Resizing a turned square used to stretch it millions of times from a side handle and stop the program.
    let mut h = job_with_square([5.0, 5.0]);
    let id = h.state().doc.vectors[0].id;
    h.state_mut().selected = vec![id];
    h.state_mut().handles_on = Some(vec![id]);
    h.run();
    let turn = h.state().rotate_handles()[2];
    let centre = h.state().to_screen(h.state().rotation_centre().unwrap());
    drag(&mut h, turn, centre + (turn - centre).rot90() * 0.3 + (turn - centre) * 0.7);
    let size = |h: &Harness<'static, App>| {
        // Its own width and height: the handles follow its turn.
        let b = h.state().turned_box().unwrap();
        (b.hi[0] - b.lo[0], b.hi[1] - b.lo[1])
    };
    for k in 0..8 {
        h.state_mut().selected = vec![id];
        h.state_mut().handles_on = Some(vec![id]);
        h.run();
        let (w, tall) = size(&h);
        let (at, _) = h.state().handle_rects()[k];
        let away = if k >= 4 {
            if k % 2 == 0 {
                egui::vec2(0.0, 30.0)
            } else {
                egui::vec2(30.0, 0.0)
            }
        } else {
            egui::vec2(25.0, 25.0)
        };
        drag(&mut h, at, at + away);
        let (nw, nh) = size(&h);
        assert!(nw < 20.0 && nh < 20.0, "handle {k}: {nw} x {nh}");
        if k == 4 || k == 6 {
            assert!(
                (nw - w).abs() < 1e-6 && (nh - tall).abs() > 1e-3,
                "a top or bottom handle only changes the height: {w} {tall} -> {nw} {nh}"
            );
        }
        if k == 5 || k == 7 {
            assert!((nh - tall).abs() < 1e-6 && (nw - w).abs() > 1e-3, "a side handle only changes the width: {w} {tall} -> {nw} {nh}");
        }
    }
}

/// Dashes are drawn only where the line crosses what shows, however far it reaches.
#[test]
fn a_huge_dashed_outline_draws_only_what_shows() {
    let view = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));
    let far = [egui::pos2(-1e12, 300.0), egui::pos2(1e12, 300.0), egui::pos2(f32::NAN, 0.0), egui::pos2(10.0, 10.0)];
    let shapes = crate::ui::drawing::canvas::dashed_within(&far, egui::Stroke::new(1.0, egui::Color32::BLACK), 4.0, 3.0, view);
    assert!(!shapes.is_empty() && shapes.len() < 200, "{} dashes", shapes.len());
}

#[test]
fn with_handles_a_side_stretches_one_way_and_without_them_nothing_moves() {
    let mut h = job_with_square([5.0, 5.0]);
    let (lo, hi) = crate::geom::bbox(&h.state().doc.vectors[0].paths).unwrap();
    let (w, tall) = (hi[0] - lo[0], hi[1] - lo[1]);
    let side = h.state().to_screen([hi[0], (lo[1] + hi[1]) / 2.0]);
    let further = h.state().to_screen([hi[0] + 1.0, (lo[1] + hi[1]) / 2.0]);
    let size = |h: &Harness<'static, App>| {
        let (a, b) = crate::geom::bbox(&h.state().doc.vectors[0].paths).unwrap();
        (a, b[0] - a[0], b[1] - a[1])
    };
    let id = h.state().doc.vectors[0].id;
    // Selected, no handles (the first selection mode): dragging there changes nothing, as
    // a selection is only dragged with its handles on.
    h.state_mut().selected = vec![id];
    h.state_mut().handles_on = None;
    h.run();
    drag(&mut h, side, further);
    let (at, nw, nh) = size(&h);
    assert!((nw - w).abs() < 1e-6 && (nh - tall).abs() < 1e-6, "same size");
    assert!((at[0] - lo[0]).abs() < 1e-9, "not moved");
    h.state_mut().selected = vec![id];
    h.run();
    // With them: the left side stays, and only the width changes.
    h.state_mut().handles_on = Some(vec![id]);
    h.run();
    // The handle is drawn 8 pixels out from the side.
    let out = egui::vec2(8.0, 0.0);
    assert!((h.state().handle_rects()[5].0 - (side + out)).length() < 0.01);
    drag(&mut h, side + out, further + out);
    let (at, nw, nh) = size(&h);
    assert!((at[0] - lo[0]).abs() < 1e-6, "the far side stays");
    assert!((nw - w - 1.0).abs() < 0.1, "{nw}");
    assert!((nh - tall).abs() < 1e-6, "the height doesn't change");
}

#[test]
fn ctrl_shift_v_makes_a_mirrored_copy_about_the_job_centre() {
    let mut h = job_with_square([1.0, 1.0]);
    let height = h.state().doc.job.height;
    let (lo, hi) = crate::geom::bbox(&h.state().doc.vectors[0].paths).unwrap();
    h.key_press_modifiers(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::V);
    h.run();
    assert_eq!(h.state().doc.vectors.len(), 2);
    let (a, b) = crate::geom::bbox(&h.state().doc.vectors[1].paths).unwrap();
    assert!((a[1] - (height - hi[1])).abs() < 1e-9 && (b[1] - (height - lo[1])).abs() < 1e-9);
}

#[test]
fn locked_guides_stay_where_they_are() {
    let mut h = job_with_square([1.0, 1.0]);
    h.state_mut().doc.guides.push(crate::ui::drawing::snap::Guide::straight(true, 6.0));
    h.run();
    let at = h.state().to_screen([6.0, 6.0]);
    assert_eq!(h.state().guide_at(at), Some(0));
    h.state_mut().view2d.guides_locked = true;
    assert_eq!(h.state().guide_at(at), None);
}

#[test]
fn a_whole_piece_is_aligned_once_and_keeps_its_shape() {
    let (mut h, outline, hole, beside) = sheet_with_a_piece();
    let apart = left_of(&h, hole) - left_of(&h, outline);
    h.state_mut().selected = vec![outline, hole, beside];
    h.state_mut().align_to_last_edge(crate::ui::drawing::edit::Edge::Left, true);
    h.run();
    let target = left_of(&h, beside);
    assert!((left_of(&h, outline) - target).abs() < 1e-9, "the piece's own left side reaches it");
    assert!((left_of(&h, hole) - left_of(&h, outline) - apart).abs() < 1e-9, "the piece didn't change");
    assert!((target - 7.75).abs() < 1e-9, "the shape it's lined up with stays");
}

#[test]
fn a_shape_is_aligned_alone_to_another_of_its_piece() {
    let (mut h, outline, hole, _) = sheet_with_a_piece();
    let before = box_of(&h, outline);
    h.state_mut().selected = vec![hole, outline];
    h.state_mut().align_to_last_edge(crate::ui::drawing::edit::Edge::Left, true);
    h.run();
    assert_eq!(box_of(&h, outline), before, "the outline stays");
    assert!((left_of(&h, hole) - before.0[0]).abs() < 1e-9);
}

#[test]
fn turning_or_flipping_a_shape_takes_its_piece_along_unless_adjusting() {
    let (mut h, outline, hole, _) = sheet_with_a_piece();
    // The hole, off to one side, then shows whether the piece turned around its own middle.
    h.state_mut().adjust_piece = true;
    h.state_mut().selected = vec![hole];
    h.state_mut().translate_selected(0.5, 0.0);
    h.state_mut().adjust_piece = false;
    h.run();
    let (lo, hi) = box_of(&h, outline);
    let middle = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    let centre = |h: &Harness<'static, App>, id: u64| {
        let (a, b) = box_of(h, id);
        [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]
    };
    let hole_at = centre(&h, hole);
    h.state_mut().selected = vec![hole];
    h.state_mut().turn_selected(90.0);
    h.run();
    let turned = centre(&h, hole);
    let (x, y) = (hole_at[0] - middle[0], hole_at[1] - middle[1]);
    assert!((turned[0] - (middle[0] - y)).abs() < 1e-6 && (turned[1] - (middle[1] + x)).abs() < 1e-6, "{turned:?}");
    assert!((centre(&h, outline)[0] - middle[0]).abs() < 1e-6, "the outline turned on the spot");
    // Flipping the same way, and it comes back.
    let before = centre(&h, hole);
    h.state_mut().mirror(true, None, false, false);
    h.run();
    assert!((centre(&h, hole)[0] - (2.0 * middle[0] - before[0])).abs() < 1e-6);
    h.state_mut().mirror(true, None, false, false);
    h.run();
    // With adjusting on, only the shape chosen turns.
    h.state_mut().adjust_piece = true;
    let outline_before = box_of(&h, outline);
    let hole_before = centre(&h, hole);
    h.state_mut().turn_selected(45.0);
    h.run();
    assert_eq!(box_of(&h, outline), outline_before);
    assert!((centre(&h, hole)[0] - hole_before[0]).abs() < 1e-6, "on its own middle");
}

#[test]
fn a_mirrored_copy_of_a_hole_lands_across_its_piece_and_belongs_to_it() {
    let (mut h, outline, hole, _) = sheet_with_a_piece();
    h.state_mut().adjust_piece = true;
    h.state_mut().selected = vec![hole];
    h.state_mut().translate_selected(0.5, 0.0);
    h.state_mut().adjust_piece = false;
    let (lo, hi) = box_of(&h, outline);
    let (a, b) = box_of(&h, hole);
    h.state_mut().mirror(true, None, false, true);
    h.run();
    let copy = h.state().selected[0];
    assert_ne!(copy, hole);
    let (c, d) = box_of(&h, copy);
    assert!((c[0] - (lo[0] + hi[0] - b[0])).abs() < 1e-6 && (d[0] - (lo[0] + hi[0] - a[0])).abs() < 1e-6);
    let piece = |id: u64| h.state().doc.vectors.iter().find(|v| v.id == id).unwrap().piece;
    assert_eq!(piece(copy), piece(outline));
}

#[test]
fn centring_one_shape_centres_its_piece() {
    let (mut h, outline, hole, _) = sheet_with_a_piece();
    h.state_mut().adjust_piece = true;
    h.state_mut().selected = vec![hole];
    h.state_mut().translate_selected(0.5, 0.0);
    h.state_mut().adjust_piece = false;
    h.state_mut().align_selected(Some(0), Some(0));
    h.run();
    let (lo, hi) = box_of(&h, outline);
    let job = h.state().doc.job.clone();
    assert!((lo[0] + hi[0] - job.width).abs() < 1e-9 && (lo[1] + hi[1] - job.height).abs() < 1e-9);
}

#[test]
fn what_is_made_from_a_piece_stays_in_it_and_one_shape_left_is_no_piece() {
    let (mut h, outline, hole, _) = sheet_with_a_piece();
    let piece = h.state().doc.vectors.iter().find(|v| v.id == outline).unwrap().piece;
    let c = [3.0, 2.0];
    let third = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle(c, 0.25))], Prim::Circle { c, r: 0.25 });
    h.state_mut().doc.put_in_piece(&[third], piece);
    h.state_mut().selected = vec![outline, third];
    h.state_mut().offset_selected(0.1, true, false);
    let offset = h.state().selected[0];
    assert_eq!(h.state().doc.vectors.iter().find(|v| v.id == offset).unwrap().piece, piece);
    // Deleting all but one ends the piece.
    h.state_mut().selected = vec![outline, third, offset];
    h.state_mut().delete_selected();
    h.run();
    assert_eq!(h.state().doc.vectors.iter().find(|v| v.id == hole).unwrap().piece, None);
    // And undo brings it all back.
    h.state_mut().do_undo();
    h.run();
    assert_eq!(h.state().doc.vectors.iter().find(|v| v.id == hole).unwrap().piece, piece);
}

#[test]
fn a_double_click_selects_the_whole_piece_and_keys_work_too() {
    let (mut h, outline, hole, beside) = sheet_with_a_piece();
    h.state_mut().selected.clear();
    h.run();
    let (a, b) = box_of(&h, hole);
    let at = h.state().to_screen([b[0], (a[1] + b[1]) / 2.0]);
    // The test's clock takes big steps, so a double click has to be allowed more time here. The
    // wait keeps the click on the button before out of it, or this would count as a triple click.
    h.ctx.options_mut(|o| o.input_options.max_double_click_delay = 3.0);
    for _ in 0..20 {
        h.step();
    }
    click_at(&mut h, at);
    assert_eq!(h.state().selected, [hole], "one click is one shape");
    click_at(&mut h, at);
    let mut got = h.state().selected.clone();
    got.sort_unstable();
    let mut want = vec![outline, hole];
    want.sort_unstable();
    assert_eq!(got, want);
    assert!(!got.contains(&beside) && h.state().handle_rects().is_empty());
    // A second click taking its time still changes between moving and resizing.
    h.ctx.options_mut(|o| o.input_options.max_double_click_delay = 0.0);
    h.state_mut().selected.clear();
    h.run();
    click_at(&mut h, at);
    assert_eq!(h.state().selected, [hole]);
    click_at(&mut h, at);
    assert_eq!(h.state().selected, [hole]);
    assert_eq!(h.state().handle_rects().len(), 8);
    // The keys.
    h.state_mut().selected = vec![hole];
    h.key_press_modifiers(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::G);
    h.run();
    assert_eq!(h.state().selected.len(), 2);
    h.key_press(egui::Key::D);
    h.run();
    assert!(h.state().adjust_piece);
    h.key_press(egui::Key::D);
    h.run();
    assert!(!h.state().adjust_piece);
    h.key_press_modifiers(egui::Modifiers::COMMAND | egui::Modifiers::ALT, egui::Key::G);
    h.run();
    assert!(h.state().doc.vectors.iter().all(|v| v.piece.is_none()));
    h.state_mut().selected = vec![outline, hole];
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::G);
    h.run();
    assert!(h.state().doc.vectors.iter().find(|v| v.id == outline).unwrap().piece.is_some());
}

#[test]
fn pieces_are_named_and_listed_with_what_cuts_them() {
    let (mut h, outline, hole, _) = cut_piece();
    h.state_mut().left_tab = crate::ui::app::LeftTab::Layers;
    h.run();
    h.get_by_label_contains("2 shapes. Toolpaths: ");
    click(&mut h, "Select Piece 1");
    let mut got = h.state().selected.clone();
    got.sort_unstable();
    let mut want = vec![outline, hole];
    want.sort_unstable();
    assert_eq!(got, want);
    // A copy is the next piece, the name is kept with the project, and goes with the piece.
    h.state_mut().copy_selected();
    h.state_mut().paste();
    h.run();
    let rows = h.state().doc.pieces();
    assert_eq!(rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["Piece 1", "Piece 2"]);
    let first = rows[0].id;
    h.state_mut().doc.piece_names.insert(first, "Roue avant".into());
    h.run();
    h.get_by_label("Select Roue avant");
    let text = serde_json::to_string(&h.state().doc).unwrap();
    let back: crate::ui::app::Doc = serde_json::from_str(&text).unwrap();
    assert_eq!(back.piece_name(first), "Roue avant");
    click(&mut h, "Release Roue avant");
    assert_eq!(h.state().doc.pieces().len(), 1);
    assert!(!h.state().doc.piece_names.contains_key(&first));
    // A project from before pieces had names still shows them.
    h.state_mut().doc.piece_names.clear();
    assert_eq!(h.state().doc.pieces()[0].name, "Piece 1");
    assert_eq!(h.state().doc.next_piece_name(), "Piece 2");
}

#[test]
fn corners_keep_proportions_unless_alt_is_held() {
    use crate::ui::drawing::canvas::{keep_proportions, turned_degrees};
    // A box 4 wide, 2 high, from its bottom left corner: the shorter way wins.
    let got = keep_proportions([4.0, 2.0], [8.0, 2.5], [0.0, 0.0]);
    assert!((got[0] - 5.0).abs() < 1e-9 && (got[1] - 2.5).abs() < 1e-9, "{got:?}");
    let got = keep_proportions([4.0, 2.0], [3.0, 6.0], [0.0, 0.0]);
    assert!((got[0] - 3.0).abs() < 1e-9 && (got[1] - 1.5).abs() < 1e-9, "{got:?}");
    // Across the anchor it comes out mirrored, still in proportion.
    let got = keep_proportions([4.0, 2.0], [-8.0, -1.0], [0.0, 0.0]);
    assert!((got[0] + 2.0).abs() < 1e-9 && (got[1] + 1.0).abs() < 1e-9, "{got:?}");

    // Anticlockwise is positive on the sheet; Alt goes in steps of 15.
    assert!((turned_degrees([0.0, 0.0], [1.0, 0.0], [0.0, 1.0], false) - 90.0).abs() < 1e-9);
    assert!((turned_degrees([0.0, 0.0], [1.0, 0.0], [0.0, -1.0], false) + 90.0).abs() < 1e-9);
    let at = |d: f64| [d.to_radians().cos(), d.to_radians().sin()];
    for (mouse, wanted) in [(22.0, 15.0), (23.0, 30.0), (-22.0, -15.0), (-23.0, -30.0), (5.0, 0.0)] {
        assert!((turned_degrees([0.0, 0.0], [1.0, 0.0], at(mouse), true) - wanted).abs() < 1e-9, "{mouse}");
    }
}

#[test]
fn dragging_a_turning_handle_turns_the_selection_about_its_centre() {
    let mut h = job_with_square([5.0, 5.0]);
    let id = h.state().doc.vectors[0].id;
    let (lo, hi) = crate::geom::bbox(&h.state().doc.vectors[0].paths).unwrap();
    let middle = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    assert!(h.state().rotate_handles().is_empty(), "nothing until a click on the selection");
    h.state_mut().handles_on = Some(vec![id]);
    h.run();
    let handles = h.state().rotate_handles();
    assert_eq!(handles.len(), 4);
    assert_eq!(h.state().handle_rects().len(), 8, "the resizing handles are still there");
    // Beyond the corner, on the outside.
    assert!(handles[0].x < h.state().to_screen(lo).x && handles[0].y > h.state().to_screen(lo).y);

    // A quarter turn round the middle.
    let start = handles[2];
    let c = h.state().to_screen(middle);
    let turned = c + egui::vec2(start.y - c.y, c.x - start.x);
    drag(&mut h, start, turned);
    let (a, b) = crate::geom::bbox(&h.state().doc.vectors[0].paths).unwrap();
    assert!((a[0] - lo[0]).abs() < 1e-3 && (b[1] - hi[1]).abs() < 1e-3, "a square turned a quarter is the same square: {a:?} {b:?}");
    let first = h.state().doc.vectors[0].paths[0].pts[0];
    h.state_mut().do_undo();
    h.run();
    let back = h.state().doc.vectors[0].paths[0].pts[0];
    assert!((first[0] - back[0]).abs() + (first[1] - back[1]).abs() > 0.1, "the points really moved, and undo takes them back");

    // The centre can be moved, and then that's what it turns about.
    h.state_mut().selected = vec![id];
    h.state_mut().handles_on = Some(vec![id]);
    h.run();
    let c = h.state().to_screen(h.state().rotation_centre().unwrap());
    let elsewhere = h.state().to_screen([lo[0] - 1.0, lo[1] - 1.0]);
    drag(&mut h, c, elsewhere);
    let moved = h.state().rotation_centre().unwrap();
    assert!((moved[0] - (lo[0] - 1.0)).abs() < 0.2 && (moved[1] - (lo[1] - 1.0)).abs() < 0.2, "{moved:?}");
    assert!(crate::geom::bbox(&h.state().doc.vectors[0].paths).unwrap().0[0] == lo[0], "moving the centre moves nothing else");
    let start = h.state().rotate_handles()[2];
    let c = h.state().to_screen(moved);
    drag(&mut h, start, c + egui::vec2(start.y - c.y, c.x - start.x));
    let (a, _) = crate::geom::bbox(&h.state().doc.vectors[0].paths).unwrap();
    assert!((a[0] - lo[0]).abs() > 0.5, "it swung round the new centre: {a:?}");
}

#[test]
fn a_piece_turns_as_one_from_the_handles() {
    let mut h = job_with_square([3.0, 3.0]);
    let first = h.state().doc.vectors[0].id;
    let second = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([7.0, 3.0], 1.0, 1.0, 0.0))], Prim::Free);
    h.state_mut().selected = vec![first, second];
    h.state_mut().make_piece();
    h.state_mut().selected = vec![first];
    h.state_mut().handles_on = Some(vec![first]);
    h.run();
    let other = |h: &Harness<'static, App>| h.state().doc.vectors.iter().find(|v| v.id == second).unwrap().paths[0].pts[0];
    let before = other(&h);
    let c = h.state().to_screen(h.state().rotation_centre().unwrap());
    let start = h.state().rotate_handles()[2];
    drag(&mut h, start, c + egui::vec2(start.y - c.y, c.x - start.x));
    assert!((other(&h)[0] - before[0]).abs() > 0.5, "the rest of the piece went round too");
}

#[test]
fn each_kind_of_move_is_told_apart_for_drawing() {
    use crate::cam::toolpath::{move_kind, Move, MoveKind};
    let at = [1.0, 1.0, 5.0];
    assert_eq!(move_kind(at, &Move { p: [1.0, 1.0, -2.0], rapid: false, join: false }), MoveKind::Plunge);
    assert_eq!(move_kind([1.0, 1.0, -2.0], &Move { p: [1.0, 1.0, 5.0], rapid: true, join: false }), MoveKind::Retract);
    assert_eq!(move_kind(at, &Move { p: [4.0, 1.0, 5.0], rapid: true, join: false }), MoveKind::Rapid);
    assert_eq!(move_kind(at, &Move { p: [1.0, 1.0, 2.0], rapid: true, join: false }), MoveKind::Rapid, "fast and down is a fast move");
    assert_eq!(move_kind(at, &Move { p: [4.0, 1.0, -2.0], rapid: false, join: false }), MoveKind::Cut, "a ramp cuts");
}

#[test]
fn a_value_typed_while_dragging_makes_the_move_exact() {
    use crate::ui::drawing::canvas::Drag;
    let mut h = job_with_square([3.0, 3.0]);
    let id = h.state().doc.vectors[0].id;
    let first = |h: &Harness<'static, App>| h.state().doc.vectors[0].paths[0].pts[0];
    let before = first(&h);
    h.state_mut().selected = vec![id];
    // Dragged 1 to the right so far; typing 3,4 makes it exactly that.
    h.state_mut().translate_selected(1.0, 0.0);
    h.state_mut().view2d.drag = Drag::Move { last: [6.0, 5.0], start: [5.0, 5.0] };
    h.run();
    h.input_mut().events.push(egui::Event::Text("3,4".into()));
    h.run();
    assert_eq!(h.state().typed, "3,4");
    h.key_press(egui::Key::Enter);
    h.run();
    let now = first(&h);
    assert!((now[0] - before[0] - 3.0).abs() < 1e-9 && (now[1] - before[1] - 4.0).abs() < 1e-9, "{before:?} {now:?}");
    assert!(matches!(h.state().view2d.drag, Drag::None));

    // One number: that distance along the way it was going.
    let before = first(&h);
    h.state_mut().translate_selected(0.0, 1.0);
    h.state_mut().view2d.drag = Drag::Move { last: [5.0, 6.0], start: [5.0, 5.0] };
    h.input_mut().events.push(egui::Event::Text("2.5".into()));
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    let now = first(&h);
    assert!((now[0] - before[0]).abs() < 1e-9 && (now[1] - before[1] - 2.5).abs() < 1e-9);

    // A turn: exactly the angle typed, from where it started. Keys like 9 don't turn it as well.
    let orig = vec![(id, h.state().doc.vectors[0].paths.clone())];
    let (lo, hi) = crate::geom::bbox(&orig[0].1).unwrap();
    let centre = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    h.state_mut().view2d.drag = Drag::Rotate { centre, start: [hi[0], centre[1]], so_far: 0.0, orig: orig.clone() };
    h.input_mut().events.push(egui::Event::Text("90".into()));
    h.key_press(egui::Key::Num9);
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    let p0 = orig[0].1[0].pts[0];
    let p1 = h.state().doc.vectors[0].paths[0].pts[0];
    let expect = [centre[0] - (p0[1] - centre[1]), centre[1] + (p0[0] - centre[0])];
    assert!((p1[0] - expect[0]).abs() < 1e-9 && (p1[1] - expect[1]).abs() < 1e-9, "{p1:?} {expect:?}");
    assert!(crate::ui::drawing::canvas::typed_numbers("1,2,3").is_none() && crate::ui::drawing::canvas::typed_numbers("-1.5").is_some());
}

#[test]
fn a_value_typed_while_dragging_a_point_places_it() {
    use crate::ui::drawing::canvas::Drag;
    let mut h = job_with_square([3.0, 3.0]);
    let id = h.state().doc.vectors[0].id;
    h.state_mut().selected = vec![id];
    h.state_mut().tool = crate::ui::app::Tool2::Nodes;
    h.run();
    let point = |h: &Harness<'static, App>| h.state().doc.vectors[0].paths[0].pts[0];
    let start = point(&h);
    // Dragged a little up so far: 0.75 puts it exactly that far up from where it was.
    h.state_mut().doc.vectors[0].paths[0].pts[0] = [start[0], start[1] + 0.2];
    h.state_mut().view2d.drag = Drag::Node { id, path: 0, index: 0, start };
    h.input_mut().events.push(egui::Event::Text("0.75".into()));
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    let now = point(&h);
    assert!((now[0] - start[0]).abs() < 1e-9 && (now[1] - start[1] - 0.75).abs() < 1e-9, "{start:?} {now:?}");
    assert!(matches!(h.state().view2d.drag, Drag::None));
    // Two values: by that much each way from where it was.
    let start = point(&h);
    h.state_mut().view2d.drag = Drag::Node { id, path: 0, index: 0, start };
    h.input_mut().events.push(egui::Event::Text("-1,0.5".into()));
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    let now = point(&h);
    assert!((now[0] - start[0] + 1.0).abs() < 1e-9 && (now[1] - start[1] - 0.5).abs() < 1e-9, "{start:?} {now:?}");
}

#[test]
fn single_line_text_is_engraved_along_its_lines() {
    let mut h = job_with_square([8.0, 8.0]);
    let style = crate::fonts::TextStyle { font: "Single Line Sans".into(), ..Default::default() };
    let prim = Prim::Text { at: [1.0, 1.0], height: 1.0, text: "HI".into(), style };
    let id = h.state_mut().doc.add_vector(prim.paths(), prim);
    assert!(h.state().doc.vectors.iter().find(|v| v.id == id).unwrap().paths.iter().all(|p| !p.closed));
    h.state_mut().selected = vec![id];
    h.state_mut().start_op(crate::cam::toolpath::OpKind::Engrave);
    h.state_mut().calculate_op();
    h.run();
    let tp = h.state().doc.toolpaths.last().expect("a toolpath");
    let cuts = tp.moves.iter().filter(|m| !m.rapid).count();
    assert!(cuts > 6, "the tool follows the strokes: {cuts} cuts");
    // Saved and read back, the text keeps its font.
    let text = serde_json::to_string(&h.state().doc).unwrap();
    assert!(text.contains("Single Line Sans"));
    let back: crate::ui::app::Doc = serde_json::from_str(&text).unwrap();
    assert!(back.vectors.iter().any(|v| matches!(&v.prim, Prim::Text { style, .. } if style.font == "Single Line Sans")));
}

#[test]
fn a_text_is_fitted_into_the_selected_shape() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().start_draw(crate::ui::app::DrawKind::Text);
    h.run();
    assert!(h.query_by_label("Fit to Selected Shape").is_some());
    h.get_by_label("Fit to Selected Shape").click();
    h.run();
    let LeftForm::Draw(f) = &h.state().left else { panic!("the text form is open") };
    let paths = crate::fonts::text_paths(&f.text, f.text_height, f.c, &f.text_style);
    let (lo, hi) = crate::geom::bbox(paths.iter()).unwrap();
    // The square is 2 wide round 5,5: the text fills it across and sits in its middle.
    assert!((hi[0] - lo[0] - 2.0).abs() < 1e-6, "{lo:?} {hi:?}");
    assert!(((lo[1] + hi[1]) / 2.0 - 5.0).abs() < 1e-6);
}

/// With a text chosen, a click between two of its letters brings them closer, and Shift moves
/// them apart.
#[test]
fn a_click_between_letters_moves_them() {
    let mut h = job_with_square([5.0, 5.0]);
    let prim = Prim::Text { at: [2.0, 5.0], height: 1.0, text: "WAV".into(), style: crate::fonts::TextStyle::default() };
    let id = h.state_mut().doc.add_vector(prim.paths(), prim);
    h.state_mut().selected = vec![id];
    h.run();
    let carets = crate::fonts::letter_carets("WAV", 1.0, [2.0, 5.0], &crate::fonts::TextStyle::default());
    let a = carets[1];
    let gap = h.state().to_screen([a.x, a.base + 0.5]);
    assert!(h.state().text_gap_under(gap).is_some());
    click_at(&mut h, gap);
    let gaps = |h: &Harness<'static, App>| match &h.state().doc.vectors.iter().find(|v| v.id == id).unwrap().prim {
        Prim::Text { style, .. } => style.letter_gaps.clone(),
        _ => Vec::new(),
    };
    assert!(gaps(&h).get(1).is_some_and(|g| *g < 0.0), "closer: {:?}", gaps(&h));
    assert_eq!(h.state().selected, vec![id], "the text stays chosen");
    h.state_mut().do_undo();
    assert!(gaps(&h).is_empty(), "one undo step");
    // Alt: every letter of the line, by the same.
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::ALT));
    click_at(&mut h, gap);
    let all = gaps(&h);
    assert!(all.len() == 3 && all[0] == 0.0 && all[1] < 0.0 && (all[1] - all[2]).abs() < 1e-9, "{all:?}");
}

/// The fonts chosen lately come first in the list.
#[test]
fn the_last_fonts_chosen_head_the_list() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    click(&mut h, "Draw text");
    h.state_mut().open_font_list = Some(String::new());
    h.run();
    assert!(h.query_by_label("Recently used").is_none());
    click(&mut h, "Single Line Script (single line)");
    h.state_mut().open_font_list = Some(String::new());
    h.run();
    h.get_by_label("Recently used");
    assert_eq!(h.get_all_by_label("Single Line Script (single line)").count(), 2, "among the last ones, and in its place");
}

/// A set grid spacing is what pointer positions snap to, whatever the zoom; 0 goes back to
/// following the zoom.
#[test]
fn a_set_grid_spacing_is_snapped_to() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().view2d.snap = true;
    h.state_mut().view2d.snap_shapes = false;
    h.state_mut().shown.guides = false;
    h.state_mut().view2d.grid_spacing = 0.75;
    let p = h.state().snapped([1.1, 2.0]);
    let zero = h.state().doc.job.origin();
    let on = |v: f64, z: f64| (((v - z) / 0.75).round() * 0.75 + z - v).abs() < 1e-9;
    assert!(on(p[0], zero[0]) && on(p[1], zero[1]), "{p:?}");
    h.state_mut().view2d.grid_spacing = 0.0;
    assert!(h.state().grid_steps().0 > 0.0);
}

#[test]
fn another_job_opened_in_the_same_window_is_fitted_to_it() {
    let mut h = harness();
    h.state_mut().new_file();
    h.state_mut().left = LeftForm::None;
    h.run();
    let small = h.state().view2d.scale;
    // A job ten times as wide, as another project opened over this one.
    let mut doc = h.state().doc.clone();
    doc.job.width *= 10.0;
    doc.job.height *= 10.0;
    h.state_mut().doc = doc;
    h.state_mut().reset_state();
    h.state_mut().screen = Screen::Work;
    h.run();
    let big = h.state().view2d.scale;
    assert!(big < small * 0.2, "zoomed out to the new job: {small} then {big}");
}

#[test]
fn the_selection_card_shows_what_is_selected() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().persona = crate::ui::app::Persona::Design;
    h.run();
    assert!(h.query_by_label_contains("Selected shape").is_none(), "nothing selected, no card");
    let id = h
        .state_mut()
        .doc
        .add_vector(vec![crate::geom::Path::closed(crate::geom::circle([5.0, 5.0], 1.0))], Prim::Circle { c: [5.0, 5.0], r: 1.0 });
    h.state_mut().selected = vec![id];
    h.run();
    h.get_by_label_contains("Selected shape");
    h.state_mut().set_persona(crate::ui::app::Persona::Machining);
    h.run();
    assert!(h.query_by_label_contains("Selected shape").is_none(), "not in Machining");
}

/// A shape not selected yet is only selected by the first press, even dragged: it doesn't move.
/// Selected, it still doesn't move until a click shows its handles (the second selection mode);
/// only then does a drag move it. So choosing a shape never moves it by mistake.
#[test]
fn the_first_press_on_a_shape_only_selects_it() {
    let mut h = job_with_square([5.0, 5.0]);
    let id = h.state().doc.vectors[0].id;
    h.state_mut().selected.clear();
    h.run();
    let box_of = |h: &Harness<'static, App>| crate::geom::bbox(&h.state().doc.vectors[0].paths).unwrap();
    let before = box_of(&h);
    // From the square's left edge, 2 inches to the right.
    let (from, to) = (h.state().to_screen([4.0, 5.0]), h.state().to_screen([6.0, 5.0]));
    drag(&mut h, from, to);
    assert_eq!(h.state().selected, vec![id], "the first drag selects it");
    assert_eq!(box_of(&h), before, "and doesn't move it");
    // Selected without its handles (the first mode): a drag still doesn't move it.
    drag(&mut h, from, to);
    assert_eq!(box_of(&h), before, "no move in the first selection mode");
    // A click on it shows its handles (the second mode); then a drag moves it.
    click_at(&mut h, from);
    assert_eq!(h.state().handles_on.as_deref(), Some([id].as_slice()));
    drag(&mut h, from, to);
    let after = box_of(&h);
    assert!((after.0[0] - before.0[0] - 2.0).abs() < 0.05, "with its handles the drag moves it: {:?} → {:?}", before, after);
}

/// A pasted copy comes selected with its handles showing, exactly where the original is (the
/// person's way: copy, paste, then move it by a known distance), and moves with the first drag
/// though it lies on the original.
#[test]
fn a_pasted_copy_is_ready_to_move() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().copy_selected();
    h.state_mut().paste();
    h.run();
    let copy = h.state().doc.vectors[1].id;
    assert_eq!(h.state().selected, vec![copy]);
    assert_eq!(h.state().handles_on.as_deref(), Some([copy].as_slice()), "its handles show at once");
    let box_of = |h: &Harness<'static, App>| crate::geom::bbox(&h.state().doc.vectors[1].paths).unwrap();
    let before = box_of(&h);
    let original = crate::geom::bbox(&h.state().doc.vectors[0].paths).unwrap();
    assert_eq!(before, original, "pasted in place");
    let edge = [before.0[0], (before.0[1] + before.1[1]) / 2.0];
    let (from, to) = (h.state().to_screen(edge), h.state().to_screen([edge[0], edge[1] - 2.0]));
    drag(&mut h, from, to);
    let after = box_of(&h);
    assert!((before.0[1] - after.0[1] - 2.0).abs() < 0.05, "the first drag moves the copy: {before:?} → {after:?}");
    assert_eq!(crate::geom::bbox(&h.state().doc.vectors[0].paths).unwrap(), original, "the original stays");
}

/// The arrow keys move a selection in either mode, handles showing or not: any non-empty
/// selection is nudged, the handles flag only widening
/// what is redrawn. Only dragging waits for the handles.
#[test]
fn the_arrows_move_a_selection_without_its_handles() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().handles_on = None;
    h.run();
    let before = crate::geom::bbox(&h.state().doc.vectors[0].paths).unwrap();
    h.key_press(egui::Key::ArrowRight);
    h.run();
    let after = crate::geom::bbox(&h.state().doc.vectors[0].paths).unwrap();
    assert!(after.0[0] > before.0[0], "moved right: {before:?} → {after:?}");
}

/// A shape's form places it by any of nine points of its box (here its bottom left corner),
/// counted from the same point of the selected shape; Enter in the form draws it, as Apply does.
#[test]
fn a_shape_is_placed_by_a_corner_from_the_selection_and_enter_draws_it() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    // A triangle from (4, 4) to (6, 6): selected, it is what the new shape is placed from.
    let id = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(vec![[4.0, 4.0], [6.0, 4.0], [5.0, 6.0]])], Prim::Free);
    h.state_mut().selected = vec![id];
    h.run();
    h.state_mut().start_draw(crate::ui::app::DrawKind::Rect);
    if let LeftForm::Draw(f) = &mut h.state_mut().left {
        (f.c, f.w, f.h, f.corner) = ([10.0, 10.0], 2.0, 1.0, 0.0);
    }
    h.run();
    h.get_by_label("Placed by BottomLeft").click();
    h.run();
    h.get_by_label("From the selection").click();
    h.run();
    // The rectangle's bottom left (9, 9.5) from the triangle's (4, 4).
    assert!(h.query_all_by_value("5.0").count() >= 1 && h.query_all_by_value("5.5").count() >= 1, "X and Y from the triangle's corner");
    h.get_all_by_value("5.0").next().unwrap().focus();
    h.run();
    h.get_all_by_value("5.0").next().unwrap().type_text("1");
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    assert_eq!(h.state().doc.vectors.len(), 2, "Enter drew it");
    let (lo, hi) = crate::geom::bbox(&h.state().doc.vectors[1].paths).unwrap();
    // "1" replaced the whole of "5.0" (a box reached is all chosen): 1 from the triangle's corner.
    assert!((lo[0] - 5.0).abs() < 1e-9 && (lo[1] - 9.5).abs() < 1e-9 && (hi[0] - lo[0] - 2.0).abs() < 1e-9, "{lo:?} {hi:?}");
}

/// The middles of the sides can hold a shape too: Set Size grows from the middle of the left side.
#[test]
fn the_middles_of_the_sides_are_anchors_too() {
    assert_eq!(crate::ui::drawing::edit::anchor_point([0.0, 0.0], [4.0, 2.0], Datum::Left), [0.0, 1.0]);
    assert_eq!(crate::ui::drawing::edit::anchor_point([0.0, 0.0], [4.0, 2.0], Datum::Top), [2.0, 2.0]);
    assert_eq!(crate::ui::drawing::edit::anchor_point([0.0, 0.0], [4.0, 2.0], Datum::Right), [4.0, 1.0]);
    assert_eq!(crate::ui::drawing::edit::anchor_point([0.0, 0.0], [4.0, 2.0], Datum::Bottom), [2.0, 0.0]);
    let mut h = job_with_square([5.0, 5.0]);
    click(&mut h, "Move");
    h.get_by_label("Anchor Left").click();
    h.run();
    let LeftForm::Xform(f) = &h.state().left else { panic!("the move form is open") };
    assert_eq!(f.anchor, Datum::Left);
}

/// The measure tool: dragging between two points shows their distance, angle and legs in its
/// panel; on "A shape", clicking a straight side of a rectangle measures that side and the
/// whole outline.
#[test]
fn the_measure_tool_measures_two_points_and_a_shape() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().view2d.snap = false;
    let id = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([5.0, 5.0], 4.0, 2.0, 0.0))], Prim::Free);
    h.state_mut().tool = crate::ui::app::Tool2::Measure;
    h.run();
    let (a, b) = (h.state().to_screen([1.0, 1.0]), h.state().to_screen([4.0, 5.0]));
    drag(&mut h, a, b);
    let (p, q) = h.state().measure.line.unwrap();
    let d = (q[0] - p[0]).hypot(q[1] - p[1]);
    assert!((d - 5.0).abs() < 0.05, "3 across and 4 up: {d}");
    h.get_by_label("Two points");
    h.get_by_label("A shape").click();
    h.run();
    // The top side of the rectangle, from (3, 6) to (7, 6).
    let at = h.state().to_screen([5.0, 6.0]);
    click_at(&mut h, at);
    let piece = h.state().inspected_piece().expect("a piece clicked");
    assert_eq!(h.state().measure.inspected.as_ref().unwrap().vector, id);
    assert_eq!(piece.kind, crate::ui::drawing::measure::PieceKind::Line);
    assert!((piece.length - 4.0).abs() < 1e-9, "{}", piece.length);
}

/// With the measure tool, the point under the pointer catches on a shape's corner as soon as
/// the pointer comes near it, before any click: that is where the measure starts, and its mark
/// is drawn there.
#[test]
fn the_measure_tool_shows_where_its_point_catches() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([5.0, 5.0], 4.0, 2.0, 0.0))], Prim::Free);
    h.state_mut().tool = crate::ui::app::Tool2::Measure;
    h.run();
    // Two pixels off the corner at (3, 4).
    let near = h.state().to_screen([3.0, 4.0]) + egui::vec2(2.0, -2.0);
    h.hover_at(near);
    h.run();
    let at = h.state().measure.cursor.expect("the pointer's point");
    assert!((at[0] - 3.0).abs() < 1e-9 && (at[1] - 4.0).abs() < 1e-9, "caught on the corner: {at:?}");
    assert!(h.state().view2d.cursor.is_some_and(|w| h.state().smart_snap(w).is_some()), "its mark is the corner's");
}

/// The measure takes two clicks: after the first, the line follows the pointer; the second
/// places the other end and the measure stays. Escape drops a measure begun, and the tool stays.
#[test]
fn the_measure_takes_two_clicks() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().view2d.snap = false;
    h.state_mut().tool = crate::ui::app::Tool2::Measure;
    h.run();
    let at = |h: &Harness<'static, App>, p: [f64; 2]| h.state().to_screen(p);
    let a = at(&h, [1.0, 1.0]);
    click_at(&mut h, a);
    assert!(h.state().measure.pending, "the first point is placed");
    let b = at(&h, [4.0, 5.0]);
    h.hover_at(b);
    h.run();
    let (p, q) = h.state().measure.line.unwrap();
    assert!(((q[0] - p[0]).hypot(q[1] - p[1]) - 5.0).abs() < 0.05, "the line follows the pointer");
    click_at(&mut h, b);
    assert!(!h.state().measure.pending, "the second click ends it");
    let c = at(&h, [8.0, 8.0]);
    h.hover_at(c);
    h.run();
    let (p, q) = h.state().measure.line.unwrap();
    assert!(((q[0] - p[0]).hypot(q[1] - p[1]) - 5.0).abs() < 0.05, "the measure stays where it was placed");
    // A new one, dropped with Escape: the tool stays.
    click_at(&mut h, c);
    assert!(h.state().measure.pending);
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(!h.state().measure.pending && h.state().measure.line.is_none());
    assert_eq!(h.state().tool, crate::ui::app::Tool2::Measure);
}

/// The person's report: a circle given as a diameter stays so for the next circle; a click
/// places a circle of the form's size there (holes on a square's corners, one click each); a
/// dragged circle's size goes by whole millimetres (its diameter, when given as one).
#[test]
fn circles_keep_the_diameter_go_down_with_a_click_and_drag_to_whole_sizes() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().doc.job.units = crate::ui::app::Units::Mm;
    (h.state_mut().doc.job.width, h.state_mut().doc.job.height) = (200.0, 200.0);
    h.state_mut().view2d.auto_fit = true;
    h.state_mut().view2d.rect = egui::Rect::NOTHING;
    h.state_mut().view2d.snap = false;
    h.state_mut().start_draw(crate::ui::app::DrawKind::Circle);
    h.run();
    h.get_by_label("Diameter").click();
    h.run();
    h.state_mut().left = LeftForm::None;
    h.state_mut().start_draw(crate::ui::app::DrawKind::Circle);
    h.run();
    let LeftForm::Draw(f) = &h.state().left else { panic!("the circle form") };
    assert!(f.use_dia, "the diameter is still chosen");
    // Two holes of 5 across, one click each.
    if let LeftForm::Draw(f) = &mut h.state_mut().left {
        f.r = 2.5;
    }
    h.run();
    for at in [[50.0, 50.0], [150.0, 50.0]] {
        let p = h.state().to_screen(at);
        click_at(&mut h, p);
    }
    assert_eq!(h.state().doc.vectors.len(), 2, "a circle per click");
    for (v, at) in h.state().doc.vectors.iter().zip([[50.0, 50.0], [150.0, 50.0]]) {
        let (lo, hi) = crate::geom::bbox(&v.paths).unwrap();
        assert!(((lo[0] + hi[0]) / 2.0 - at[0]).abs() < 0.5 && (hi[0] - lo[0] - 5.0).abs() < 0.01, "{lo:?} {hi:?}");
    }
    // A dragged one: 2.3 out makes 4.6 across, taken as 5.
    let (a, b) = (h.state().to_screen([100.0, 150.0]), h.state().to_screen([102.3, 150.0]));
    drag(&mut h, a, b);
    let v = h.state().doc.vectors.last().unwrap();
    let (lo, hi) = crate::geom::bbox(&v.paths).unwrap();
    assert_eq!(h.state().doc.vectors.len(), 3);
    assert!((hi[0] - lo[0] - 5.0).abs() < 0.01, "a whole diameter: {}", hi[0] - lo[0]);
}

/// Every kind of shape keeps its form's sizes and choices for the next time: a rectangle drawn
/// 30 × 12 with rounded corners of 2, placed by its bottom left, comes back so.
#[test]
fn each_shapes_form_keeps_its_last_sizes_and_choices() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().start_draw(crate::ui::app::DrawKind::Rect);
    if let LeftForm::Draw(f) = &mut h.state_mut().left {
        (f.w, f.h, f.corner, f.anchor) = (30.0, 12.0, 2.0, Datum::BottomLeft);
    }
    h.run();
    h.state_mut().left = LeftForm::None;
    h.state_mut().start_draw(crate::ui::app::DrawKind::Circle);
    h.run();
    h.state_mut().start_draw(crate::ui::app::DrawKind::Rect);
    h.run();
    let LeftForm::Draw(f) = &h.state().left else { panic!("the rectangle form") };
    assert_eq!((f.w, f.h, f.corner, f.anchor), (30.0, 12.0, 2.0, Datum::BottomLeft));
    // The circle's own settings are its own.
    let circle = h.state().draw_memory.iter().find(|m| m.kind == crate::ui::app::DrawKind::Circle).unwrap();
    assert_eq!(circle.anchor, Datum::Centre);
}

/// Sums in every value box: whole-number boxes round "8*3" to 24, as the others work it out.
#[test]
fn sums_are_worked_out_in_whole_number_boxes_too() {
    assert_eq!(crate::ui::whole_number("8*3"), Some(24));
    assert_eq!(crate::ui::whole_number("12"), Some(12));
    assert_eq!(crate::ui::whole_number("10/4"), Some(3), "2.5 rounds up");
    assert_eq!(crate::ui::typed_value("8*3"), Some(24.0));
    assert_eq!(crate::ui::drawing::canvas::typed_numbers("8*3, 2+1"), Some(vec![24.0, 3.0]));
}

/// The line form: an angle typed while the length is still 0 is kept when the length is typed,
/// and Enter in a box adds the point typed. A line's next point is held at 0, 45, 90... degrees
/// when within 3 of one.
#[test]
fn a_line_keeps_its_typed_angle_enter_adds_the_point_and_angles_catch() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().start_draw(crate::ui::app::DrawKind::Polyline);
    if let LeftForm::Draw(f) = &mut h.state_mut().left {
        f.points = vec![[1.0, 1.0]];
    }
    h.run();
    // The boxes in order: X, Y, then Angle and L, then dx, dy. Each one's text chosen, then typed over.
    let type_in = |h: &mut Harness<'static, App>, k: usize, text: &str| {
        h.get_all_by_role(egui::accesskit::Role::TextInput).nth(k).unwrap().focus();
        h.run();
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.run();
        h.get_all_by_role(egui::accesskit::Role::TextInput).nth(k).unwrap().type_text(text);
        h.run();
    };
    type_in(&mut h, 2, "45");
    type_in(&mut h, 3, "2");
    let LeftForm::Draw(f) = &h.state().left else { panic!("the line form") };
    assert!((f.step[0] - 45.0).abs() < 1e-9, "the angle stays 45: {:?}", f.step);
    h.key_press(egui::Key::Enter);
    h.run();
    let LeftForm::Draw(f) = &h.state().left else { panic!("the line form") };
    assert_eq!(f.points.len(), 2, "Enter added the point");
    let p = f.points[1];
    let r = 2.0 / 2f64.sqrt();
    assert!((p[0] - (1.0 + r)).abs() < 1e-6 && (p[1] - (1.0 + r)).abs() < 1e-6, "{p:?}");
    // Angles catch: 2 degrees off level is level.
    h.state_mut().view2d.snap = false;
    let (at, held) = h.state().line_point([11.0, 1.0 + 10.0 * 2f64.to_radians().tan()], Some([1.0, 1.0]));
    assert_eq!(held, Some(0.0));
    assert!((at[1] - 1.0).abs() < 1e-9 && (at[0] - 11.0).abs() < 1e-9, "{at:?}");
    let (_, free) = h.state().line_point([11.0, 1.0 + 10.0 * 8f64.to_radians().tan()], Some([1.0, 1.0]));
    assert_eq!(free, None, "8 degrees off stays as it is");
}

/// The person's report: an offset can take seconds in the browser. Apply first says it is working
/// it out, in the form and over the drawing, then makes the new outline.
#[test]
fn an_offset_says_it_is_working_before_it_runs() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().start_xform(crate::ui::app::Xform::Offset);
    h.run();
    let before = h.state().doc.vectors.len();
    h.get_by_label("Apply").click();
    h.step();
    h.step();
    assert!(h.state().busy_apply.is_some(), "working on it, not yet done");
    assert_eq!(h.state().doc.vectors.len(), before);
    h.get_all_by_label("Working it out...").next().expect("it says so");
    for _ in 0..5 {
        h.step();
    }
    assert!(h.state().busy_apply.is_none());
    assert_eq!(h.state().doc.vectors.len(), before + 1, "the outline is made");
}

/// The person's report: trim and fillet show what a click would take before it, with a reticle
/// caught on the line or corner.
#[test]
fn trim_and_fillet_show_what_a_click_would_take() {
    let mut h = trim_setup();
    let at = h.state().to_screen([7.0, 5.02]);
    h.hover_at(at);
    h.run();
    let (stretch, on, crossed) = h.state().trim_preview([7.0, 5.02], 0.2).expect("caught on the line");
    assert!(crossed);
    assert!((on[1] - 5.0).abs() < 1e-9, "the reticle sits on the line");
    let xs: Vec<f64> = stretch.iter().map(|p| p[0]).collect();
    assert!(
        (xs.iter().cloned().fold(f64::MAX, f64::min) - 5.0).abs() < 1e-9 && (xs.iter().cloned().fold(0.0, f64::max) - 9.0).abs() < 1e-9,
        "from the crossing to the end: {xs:?}"
    );
    assert_eq!(right_ends(&h)[1], 9.0, "nothing taken by hovering");
    // A square's corner for the fillet.
    let sq = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([15.0, 15.0], 4.0, 4.0, 0.0))], Prim::Free);
    h.state_mut().start_xform(crate::ui::app::Xform::Fillet);
    h.run();
    let (corner, arc) = h.state().fillet_preview([13.1, 13.05], 0.3, 0.5, crate::ui::drawing::edit::FilletKind::Normal).expect("a corner");
    assert_eq!(corner, [13.0, 13.0]);
    assert!(arc.is_some_and(|a| a.len() > 3));
    h.hover_at(h.state().to_screen([13.1, 13.05]));
    h.run();
    assert!(h.state().doc.vectors.iter().any(|v| v.id == sq && v.paths[0].pts.len() == 4), "nothing changed yet");
}

/// The person's request: Convert Text to Curves. Each letter becomes a shape of its own with its
/// holes, the letters of the text grouped, and their points can be edited (no longer a text).
#[test]
fn a_text_converts_to_curves_letter_by_letter() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let a = h.state_mut();
    let prim = Prim::Text { at: [1.0, 1.0], height: 2.0, text: "OB".into(), style: Default::default() };
    let id = a.doc.add_vector(prim.paths(), prim);
    let outline = a.doc.vectors.iter().find(|v| v.id == id).unwrap().paths.clone();
    a.selected = vec![id];
    a.text_to_curves();
    h.run();
    let a = h.state();
    assert!(!a.doc.vectors.iter().any(|v| matches!(v.prim, Prim::Text { .. })), "no text left");
    let group = a.doc.vectors.iter().find(|v| a.selected.contains(&v.id)).unwrap();
    assert!(group.is_group());
    let mut holes: Vec<usize> = group.members.iter().map(|m| m.paths.len()).collect();
    holes.sort();
    assert_eq!(holes, [2, 3], "O with its hole, B with its two");
    assert_eq!(
        group.paths.iter().map(|p| p.pts.len()).sum::<usize>(),
        outline.iter().map(|p| p.pts.len()).sum::<usize>(),
        "the same outline"
    );
}

/// The person's request, after their own drawing program: a pencil. A drag draws a smoothed line;
/// ending near the start closes it; starting on a selected open line's end carries it on.
#[test]
fn the_pencil_draws_closes_and_carries_on_lines() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().view2d.snap = false;
    h.state_mut().tool = crate::ui::app::Tool2::Pencil;
    h.run();
    let stroke = |h: &mut Harness<'static, App>, pts: &[[f64; 2]]| {
        let screen: Vec<Pos2> = pts.iter().map(|p| h.state().to_screen(*p)).collect();
        h.hover_at(screen[0]);
        h.run();
        h.drag_at(screen[0]);
        h.step();
        for p in &screen[1..] {
            h.hover_at(*p);
            h.step();
        }
        h.drop_at(*screen.last().unwrap());
        h.run();
    };
    // A wavy open line.
    let wave: Vec<[f64; 2]> = (0..=40).map(|i| [2.0 + i as f64 * 0.15, 5.0 + (i as f64 * 0.3).sin()]).collect();
    stroke(&mut h, &wave);
    assert_eq!(h.state().doc.vectors.len(), 1, "{}", h.state().status);
    let line = h.state().doc.vectors[0].clone();
    assert!(!line.paths[0].closed && line.paths[0].pts.len() >= 3);
    let (lo, hi) = crate::geom::bbox(&line.paths).unwrap();
    assert!((lo[0] - 2.0).abs() < 0.1 && (hi[0] - 8.0).abs() < 0.1, "{lo:?} {hi:?}");
    // A loop ending where it began: closed.
    let ring: Vec<[f64; 2]> = (0..=48)
        .map(|i| {
            let t = std::f64::consts::TAU * i as f64 / 48.0;
            [5.0 + 1.5 * t.cos(), 2.0 + 1.5 * t.sin()]
        })
        .collect();
    stroke(&mut h, &ring);
    assert_eq!(h.state().doc.vectors.len(), 2);
    assert!(h.state().doc.vectors[1].paths[0].closed, "{}", h.state().status);
    // From the end of the selected wave: it carries on, no new shape.
    h.state_mut().selected = vec![line.id];
    let end = *line.paths[0].pts.last().unwrap();
    let more: Vec<[f64; 2]> = (0..=20).map(|i| [end[0] + i as f64 * 0.1, end[1] - i as f64 * 0.05]).collect();
    stroke(&mut h, &more);
    assert_eq!(h.state().doc.vectors.len(), 2, "carried on, not a new shape");
    let longer = h.state().doc.vectors.iter().find(|v| v.id == line.id).unwrap();
    let (_, hi2) = crate::geom::bbox(&longer.paths).unwrap();
    assert!(hi2[0] > end[0] + 1.5, "{hi2:?}");
}

/// The person's request: the pencil's lines have anchors with handles, which the node tool moves.
#[test]
fn curve_anchors_and_handles_are_edited_with_the_node_tool() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().view2d.snap = false;
    let anchors = crate::bezier::through(&[[2.0, 2.0], [4.0, 4.0], [6.0, 2.0]], false);
    let prim = Prim::Bezier { anchors, closed: false };
    let id = h.state_mut().doc.add_vector(prim.paths(), prim);
    h.state_mut().selected = vec![id];
    h.state_mut().tool = crate::ui::app::Tool2::Nodes;
    h.run();
    let curve = |h: &Harness<'static, App>| match &h.state().doc.vectors[0].prim {
        Prim::Bezier { anchors, .. } => anchors.clone(),
        _ => panic!("still a curve"),
    };
    // The middle anchor dragged up: its handles come with it, and the line follows.
    let before = curve(&h)[1];
    let from = h.state().to_screen([4.0, 4.0]);
    let to = h.state().to_screen([4.0, 5.0]);
    drag(&mut h, from, to);
    let a = curve(&h)[1];
    assert!((a.at[1] - 5.0).abs() < 0.05 && (a.on[1] - before.on[1] - 1.0).abs() < 0.05, "{a:?}");
    let top = h.state().doc.vectors[0].paths[0].pts.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
    assert!((top - 5.0).abs() < 0.05, "{top}");
    // Its handle turned: the other one turns too, staying in line.
    let from = h.state().to_screen(a.on);
    let to = h.state().to_screen([a.on[0], a.on[1] + 0.6]);
    drag(&mut h, from, to);
    let b = curve(&h)[1];
    let (u, w) = ([b.at[0] - b.back[0], b.at[1] - b.back[1]], [b.on[0] - b.at[0], b.on[1] - b.at[1]]);
    assert!((u[0] * w[1] - u[1] * w[0]).abs() < 1e-6, "smooth: in line {b:?}");
    assert!(b.on[1] > a.on[1] + 0.3);
    // A double click makes it a corner.
    let at = h.state().to_screen(b.at);
    h.ctx.options_mut(|o| o.input_options.max_double_click_delay = 3.0);
    for _ in 0..20 {
        h.step();
    }
    click_at(&mut h, at);
    click_at(&mut h, at);
    assert!(!curve(&h)[1].smooth, "a corner now");
}

/// The person's request: the node tool shows what kind each point is, and changes it, as in other
/// drawing programs; the node tool and the pencil each have a button to leave them.
#[test]
fn the_node_panel_shows_and_changes_the_kind_of_point_and_closes() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().view2d.snap = false;
    let anchors = crate::bezier::through(&[[2.0, 2.0], [4.0, 4.0], [6.0, 2.0], [8.0, 4.0]], false);
    let prim = Prim::Bezier { anchors, closed: false };
    let id = h.state_mut().doc.add_vector(prim.paths(), prim);
    h.state_mut().selected = vec![id];
    h.state_mut().tool = crate::ui::app::Tool2::Nodes;
    h.run();
    let kinds = |h: &Harness<'static, App>| match &h.state().doc.vectors[0].prim {
        Prim::Bezier { anchors, .. } => anchors.iter().map(|a| a.kind()).collect::<Vec<_>>(),
        _ => panic!("still a curve"),
    };
    use crate::bezier::Kind;
    // Nothing picked: the kinds can't be chosen yet.
    assert!(h.query_by_label("No point picked.").is_some());
    // Two points picked, the second with Shift: both become sharp, then smart.
    let a = h.state().to_screen([4.0, 4.0]);
    click_at(&mut h, a);
    assert_eq!(h.state().picked_nodes, [(id, 1)]);
    let b = h.state().to_screen([6.0, 2.0]);
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
    h.run();
    click_at(&mut h, b);
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    h.run();
    assert!(h.query_by_label("2 points picked.").is_some());
    click(&mut h, "Sharp point");
    assert_eq!(kinds(&h)[1..3], [Kind::Sharp, Kind::Sharp]);
    click(&mut h, "Smart point");
    assert_eq!(kinds(&h)[1..3], [Kind::Smart, Kind::Smart]);
    // A smart point follows its neighbour when that one is dragged.
    let before = match &h.state().doc.vectors[0].prim {
        Prim::Bezier { anchors, .. } => anchors[2],
        _ => unreachable!(),
    };
    h.state_mut().picked_nodes.clear();
    let end = h.state().to_screen([8.0, 4.0]);
    let up = h.state().to_screen([8.0, 7.0]);
    drag(&mut h, end, up);
    let after = match &h.state().doc.vectors[0].prim {
        Prim::Bezier { anchors, .. } => anchors[2],
        _ => unreachable!(),
    };
    assert!(after.on[1] > before.on[1] + 0.3, "{before:?} {after:?}");
    // Smooth again from the panel.
    h.state_mut().picked_nodes = vec![(id, 1)];
    h.run();
    click(&mut h, "Smooth point");
    assert_eq!(kinds(&h)[1], Kind::Smooth);
    // Close leaves the node tool.
    click(&mut h, "Close");
    assert_eq!(h.state().tool, crate::ui::app::Tool2::Select);
    assert!(h.state().picked_nodes.is_empty());
    // And the pencil's own Close.
    h.state_mut().tool = crate::ui::app::Tool2::Pencil;
    h.run();
    click(&mut h, "Close");
    assert_eq!(h.state().tool, crate::ui::app::Tool2::Select);
}

/// The person's requests about guides: they catch on shapes while dragged, have a window with
/// their position and angle, can be turned at an angle, and can be deleted from their menu.
#[test]
fn guides_catch_on_shapes_turn_and_are_edited_and_deleted() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().view2d.snap = false;
    let (w, ht) = (h.state().doc.job.width, h.state().doc.job.height);
    let (cx, cy) = (w * 0.6, ht * 0.5);
    h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([cx, cy], w / 4.0, ht / 4.0, 0.0))], Prim::Free);
    h.state_mut().selected.clear();
    h.run();
    let px = 1.0 / h.state().view2d.scale as f64;
    let corner = [cx - w / 8.0, cy - ht / 8.0];
    // Dragged, a guide catches on the shape's corner as it goes near it.
    h.state_mut().doc.guides.push(crate::ui::drawing::snap::Guide::straight(true, w * 0.1));
    h.state_mut().view2d.drag = crate::ui::drawing::canvas::Drag::Guide(0);
    let near = h.state().to_screen([corner[0] + 3.0 * px, corner[1] + 2.0 * px]);
    let view = h.state().view2d.rect;
    h.state_mut().drag_guide(0, Some(near), true, view);
    assert!((h.state().doc.guides[0].at - corner[0]).abs() < 1e-9, "{:?} {corner:?}", h.state().doc.guides[0]);
    h.state_mut().drag_guide(0, Some(near), false, view);
    // Its window: a double click on it, away from the shape.
    let on = h.state().to_screen([corner[0], ht * 0.92]);
    h.ctx.options_mut(|o| o.input_options.max_double_click_delay = 3.0);
    for _ in 0..20 {
        h.step();
    }
    click_at(&mut h, on);
    click_at(&mut h, on);
    assert_eq!(h.state().guide_form, Some(0));
    h.get_by_label("Guide");
    // Turned to 30 degrees about its point, it catches the pointer anywhere along it.
    let undo = h.state().undo.len();
    {
        let g = &mut h.state_mut().doc.guides[0];
        g.pivot = ht * 0.2;
        g.set_angle(30.0);
    }
    let g = h.state().doc.guides[0];
    assert!(!g.is_straight() && (g.angle() - 30.0).abs() < 1e-9);
    assert_eq!(g.point(), [corner[0], ht * 0.2]);
    let reach = 60.0 * px;
    let along = [corner[0] + reach * 30f64.to_radians().cos(), ht * 0.2 + reach * 30f64.to_radians().sin()];
    let hit = h.state().smart_snap([along[0] + 1.5 * px, along[1] - 2.0 * px]).expect("caught by the guide");
    assert_eq!(hit.kind, crate::ui::drawing::snap::SnapKind::Guide);
    assert!(g.distance(hit.at) < 1e-9);
    // Back to upright: a plain guide again, at the same X.
    h.state_mut().doc.guides[0].set_angle(90.0);
    let mut plain = crate::ui::drawing::snap::Guide::straight(true, corner[0]);
    plain.pivot = ht * 0.2;
    assert_eq!(h.state().doc.guides[0], plain);
    // Delete from the window's own button; it can be undone.
    h.run();
    click(&mut h, "Delete guide");
    assert!(h.state().doc.guides.is_empty() && h.state().guide_form.is_none());
    assert!(h.state().undo.len() > undo);
    // View > Guide Lines > Add a Guide... makes one through the zero and opens its window.
    h.state_mut().add_guide();
    h.run();
    assert_eq!(h.state().doc.guides.len(), 1);
    assert_eq!(h.state().guide_form, Some(0));
    // An old file's guide (no angle) is still a plain one.
    let old: crate::ui::drawing::snap::Guide = serde_json::from_str(r#"{"vertical":false,"at":3.5}"#).unwrap();
    assert_eq!(old, crate::ui::drawing::snap::Guide::straight(false, 3.5));
}

/// The person's requests: a right click leaves a shape's form; a dimension typed with a variable
/// shows the variable's name beside its value.
#[test]
fn right_click_leaves_a_shape_form_and_dimensions_name_their_variable() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().start_draw(crate::ui::app::DrawKind::Circle);
    h.run();
    assert!(matches!(h.state().left, LeftForm::Draw(_)));
    let at = h.state().view_rect.center();
    h.hover_at(at);
    h.run();
    h.event(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Secondary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    h.event(egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Secondary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    h.run();
    assert!(matches!(h.state().left, LeftForm::None), "the form is closed");
    // A dimension typed as {len}*2 says so on the drawing.
    h.state_mut().set_variables(vec![crate::formula::Variable { name: "len".into(), value: 3.0 }]).unwrap();
    let line = h.state_mut().doc.add_vector(vec![crate::geom::Path::open(vec![[2.0, 8.0], [6.0, 8.0]])], Prim::Free);
    use crate::ui::drawing::constraints::{DimMode, Elem};
    assert!(h.state_mut().make_dimension(&[Elem::Seg { v: line, path: 0, seg: 0 }], DimMode::Smart));
    h.run();
    h.state_mut().dim.text = "{len}*2".into();
    h.run();
    click(&mut h, "Set Value");
    let c = h.state().doc.constraints[0].clone();
    assert_eq!(h.state().dim_parts(&c).unwrap().text, "6.0 (len*2)");
    // A plain number shows alone.
    h.state_mut().open_dimension(0);
    h.state_mut().dim.text = "5".into();
    h.run();
    click(&mut h, "Set Value");
    let c = h.state().doc.constraints[0].clone();
    assert_eq!(h.state().dim_parts(&c).unwrap().text, "5.0");
}

/// The person's report: moving a shape grabbed by its edge, its centre couldn't be put on another's.
/// Now the selection's own points (its centre among them) catch, wherever it was grabbed.
#[test]
fn a_moved_shape_catches_by_its_centre_wherever_it_was_grabbed() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().view2d.snap = false;
    let (w, ht) = (h.state().doc.job.width, h.state().doc.job.height);
    let unit = w.min(ht) / 10.0;
    // A circle to line up on, and a square to move.
    let target = [w * 0.3, ht * 0.5];
    let circle = Prim::Circle { c: target, r: unit };
    h.state_mut().doc.add_vector(circle.paths(), circle);
    let sq =
        h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([w * 0.7, ht * 0.3], unit, unit, 0.0))], Prim::Free);
    h.state_mut().selected = vec![sq];
    h.state_mut().handles_on = Some(vec![sq]);
    h.run();
    let px = 1.0 / h.state().view2d.scale as f64;
    let centre = |h: &Harness<'static, App>| {
        let (lo, hi) = box_of(h, sq);
        [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0]
    };
    // Grabbed on its right edge, dropped with its centre 3 pixels off the circle's centre.
    let c0 = centre(&h);
    let grab = [c0[0] + unit / 2.0 - 1.0 * px, c0[1]];
    let drop = [grab[0] + (target[0] - c0[0]) + 3.0 * px, grab[1] + (target[1] - c0[1]) - 2.0 * px];
    let (from, to) = (h.state().to_screen(grab), h.state().to_screen(drop));
    drag(&mut h, from, to);
    let c = centre(&h);
    assert!((c[0] - target[0]).abs() < 1e-9 && (c[1] - target[1]).abs() < 1e-9, "{c:?} vs {target:?}");
}

/// The person's requests about dimensions and rules: Escape cancels a dimension just made; a
/// variable typed that doesn't exist is made; the angle rule is in the menu; the last shape picked
/// for a rule stays put; the toolpath list has a line for each sheet.
#[test]
fn dimension_box_rules_and_sheet_lines() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let line = h.state_mut().doc.add_vector(vec![crate::geom::Path::open(vec![[2.0, 8.0], [6.0, 8.0]])], Prim::Free);
    use crate::ui::drawing::constraints::{DimMode, Elem, Kind};
    // Escape takes away a dimension just made.
    assert!(h.state_mut().make_dimension(&[Elem::Seg { v: line, path: 0, seg: 0 }], DimMode::Smart));
    h.run();
    h.run();
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(h.state().doc.constraints.is_empty() && h.state().dim.edit.is_none());
    // A click on the drawing away from the box does too.
    assert!(h.state_mut().make_dimension(&[Elem::Seg { v: line, path: 0, seg: 0 }], DimMode::Smart));
    h.run();
    h.run();
    let away = h.state().view_rect.left_bottom() + vec2(30.0, -30.0);
    click_at(&mut h, away);
    assert!(h.state().doc.constraints.is_empty() && h.state().dim.edit.is_none(), "{:?}", h.state().doc.constraints.len());
    // A variable named in the box that doesn't exist is made, keeping the length (4) as it is.
    assert!(h.state_mut().make_dimension(&[Elem::Seg { v: line, path: 0, seg: 0 }], DimMode::Smart));
    h.run();
    h.state_mut().dim.text = "{side}*2".into();
    h.run();
    click(&mut h, "Set Value");
    let side = h.state().doc.variables.iter().find(|v| v.name == "side").map(|v| v.value);
    assert_eq!(side, Some(2.0));
    assert!((h.state().doc.constraints[0].value - 4.0).abs() < 1e-9);
    // The angle rule, from the menu.
    h.state_mut().left_tab = crate::ui::app::LeftTab::Drawing;
    h.run();
    click(&mut h, "Rules");
    click(&mut h, Kind::Angle.name());
    assert!(matches!(&h.state().left, LeftForm::Xform(f) if f.constraint == Some(Kind::Angle)));
    h.key_press(egui::Key::Escape);
    h.run();
    // Two lines made parallel: the first picked turns, the last stays as it was.
    let a = h.state_mut().doc.add_vector(vec![crate::geom::Path::open(vec![[1.0, 1.0], [5.0, 2.0]])], Prim::Free);
    let b = h.state_mut().doc.add_vector(vec![crate::geom::Path::open(vec![[1.0, 4.0], [5.0, 4.0]])], Prim::Free);
    let seg = |v| Elem::Seg { v, path: 0, seg: 0 };
    assert!(h.state_mut().add_constraint(Kind::Parallel, vec![seg(a), seg(b)]));
    let pts = |h: &Harness<'static, App>, id| h.state().doc.vectors.iter().find(|v| v.id == id).unwrap().paths[0].pts.clone();
    assert_eq!(pts(&h, b), [[1.0, 4.0], [5.0, 4.0]], "the last picked stays put");
    let pa = pts(&h, a);
    assert!((pa[0][1] - pa[1][1]).abs() < 1e-6, "the first turned level: {pa:?}");
    // Two sheets: the toolpath list has a line for each, named after it.
    h.state_mut().add_sheet();
    h.state_mut().rename_sheet(1, "Walnut");
    h.state_mut().persona = crate::ui::app::Persona::Machining;
    h.state_mut().right_open = true;
    h.state_mut().right = RightMode::List;
    h.run();
    // The list's lines say "Show this sheet and its toolpaths" when pointed at; the first shows it.
    assert!(h.get_all_by_label("Walnut").count() >= 2, "a line in the list besides the tab");
    let lines: Vec<egui::Rect> = h.get_all_by_label("Sheet 1").map(|n| n.rect()).collect();
    let in_list = lines.into_iter().find(|r| r.left() < 400.0).expect("the first sheet's line in the list");
    click_at(&mut h, in_list.center());
    assert_eq!(h.state().doc.active_sheet, 0);
}

/// The person's request: a second click on a rounded corner puts it back; with another kind or
/// radius set, it's rounded that way instead; and that works later on too (saved, moved).
#[test]
fn a_rounded_corner_is_put_back_or_changed_by_clicking_it_again() {
    use crate::ui::drawing::edit::FilletKind;
    let mut h = job_with_square([5.0, 5.0]);
    let sq = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([15.0, 15.0], 4.0, 4.0, 0.0))], Prim::Free);
    let pts = |h: &Harness<'static, App>| h.state().doc.vectors.iter().find(|v| v.id == sq).unwrap().paths[0].pts.clone();
    let square = pts(&h);
    // Rounded, then the same click puts the corner back exactly.
    assert!(h.state_mut().fillet_at([13.05, 13.05], 0.3, 0.5, FilletKind::Normal));
    assert!(pts(&h).len() > 4);
    assert_eq!(h.state().doc.fillets.len(), 1);
    assert!(h.state_mut().refillet_at([13.2, 13.2], 0.3, 0.5, FilletKind::Normal));
    assert_eq!(pts(&h), square, "the corner as it was");
    assert!(h.state().doc.fillets.is_empty());
    // Rounded again, then a dog-bone chosen: the corner changes to it.
    assert!(h.state_mut().fillet_at([13.05, 13.05], 0.3, 0.5, FilletKind::Normal));
    assert!(h.state_mut().refillet_at([13.2, 13.2], 0.3, 0.3, FilletKind::DogBone));
    assert_eq!(h.state().doc.fillets.len(), 1);
    assert_eq!(h.state().doc.fillets[0].kind, FilletKind::DogBone);
    // Later: saved and read back, and the shape moved; a click still puts the corner back.
    let text = serde_json::to_string(&h.state().doc).unwrap();
    h.state_mut().doc = serde_json::from_str(&text).unwrap();
    h.state_mut().selected = vec![sq];
    h.state_mut().translate_selected(2.0, 1.0);
    assert!(h.state_mut().refillet_at([15.0, 14.0], 0.4, 0.3, FilletKind::DogBone));
    let moved: Vec<[f64; 2]> = square.iter().map(|p| [p[0] + 2.0, p[1] + 1.0]).collect();
    assert_eq!(pts(&h), moved);
    // The other corners are left alone by a click away from any rounded one.
    assert!(!h.state_mut().refillet_at([30.0, 30.0], 0.3, 0.3, FilletKind::DogBone));
}

/// The person's report: 3 columns and 1 line put a copy on a second line. The grid holds the shapes
/// copied in its first place: 3 by 1 is them and two copies, all on one line.
#[test]
fn columns_and_lines_count_the_shapes_copied_too() {
    let mut h = job_with_square([5.0, 5.0]);
    let id = h.state().doc.vectors[0].id;
    h.state_mut().selected = vec![id];
    h.state_mut().open_var_copy();
    {
        let f = h.state_mut().var_copy.as_mut().unwrap();
        (f.cols, f.rows, f.dx, f.dy, f.use_offset) = (3, 1, 10.0, 10.0, true);
    }
    h.run();
    h.get_by_label_contains("2 copies");
    click(&mut h, "Make the copies");
    let ys: Vec<f64> = h.state().doc.vectors.iter().map(|v| crate::geom::bbox(&v.paths).unwrap().0[1]).collect();
    assert_eq!(h.state().doc.vectors.len(), 3);
    assert!(ys.iter().all(|y| (y - ys[0]).abs() < 1e-9), "all on one line: {ys:?}");
    // 2 by 2: the square and three copies, two lines.
    h.state_mut().selected = vec![id];
    h.state_mut().open_var_copy();
    {
        let f = h.state_mut().var_copy.as_mut().unwrap();
        (f.cols, f.rows, f.dx, f.dy, f.use_offset) = (2, 2, 10.0, 10.0, true);
    }
    h.run();
    click(&mut h, "Make the copies");
    assert_eq!(h.state().doc.vectors.len(), 6);
    // The spacing as the space left between copies: the next starts that far past the last's edge.
    let (lo, hi) = crate::geom::bbox(&h.state().doc.vectors.iter().find(|v| v.id == id).unwrap().paths).unwrap();
    h.state_mut().selected = vec![id];
    h.state_mut().open_var_copy();
    {
        let f = h.state_mut().var_copy.as_mut().unwrap();
        (f.cols, f.rows, f.dx, f.dy, f.use_offset) = (2, 1, 3.0, 3.0, false);
    }
    h.run();
    click(&mut h, "Make the copies");
    let last = h.state().doc.vectors.last().unwrap();
    let (clo, _) = crate::geom::bbox(&last.paths).unwrap();
    assert!((clo[0] - (hi[0] + 3.0)).abs() < 1e-9, "{clo:?} after {hi:?}");
    let _ = lo;
}

/// Points added and taken away on a curve with the node tool, and a rectangle made a curve first.
#[test]
fn points_are_added_and_taken_away_on_a_curve() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().view2d.snap = false;
    let id = h.state().doc.vectors[0].id;
    h.state_mut().selected = vec![id];
    h.state_mut().tool = crate::ui::app::Tool2::Nodes;
    h.run();
    // The square (a plain shape) made a curve with a corner at each of its four points.
    click(&mut h, "Make it a curve with points");
    let anchors = |h: &Harness<'static, App>| match &h.state().doc.vectors[0].prim {
        Prim::Bezier { anchors, .. } => anchors.clone(),
        _ => panic!("a curve now"),
    };
    assert_eq!(anchors(&h).len(), 4);
    // A double click in the middle of its bottom side adds a point there.
    let (lo, hi) = box_of(&h, id);
    let mid = [(lo[0] + hi[0]) / 2.0, lo[1]];
    let at = h.state().to_screen(mid);
    h.ctx.options_mut(|o| o.input_options.max_double_click_delay = 3.0);
    for _ in 0..20 {
        h.step();
    }
    click_at(&mut h, at);
    click_at(&mut h, at);
    let a = anchors(&h);
    assert_eq!(a.len(), 5, "a point added");
    assert!(a.iter().any(|p| (p.at[0] - mid[0]).abs() < 0.05 && (p.at[1] - mid[1]).abs() < 1e-6));
    assert_eq!(box_of(&h, id), (lo, hi), "the shape hasn't changed");
    assert_eq!(h.state().picked_nodes.len(), 1, "the new point is picked");
    // Delete takes the picked point away; the shape stays.
    h.key_press(egui::Key::Delete);
    h.run();
    assert_eq!(anchors(&h).len(), 4);
    assert_eq!(h.state().doc.vectors.len(), 1, "the shape is still there");
}

/// The node tool, continued: points picked with a box, moved with the arrow keys, a line cut at a
/// point, and a line opened and closed.
#[test]
fn points_picked_with_a_box_nudged_cut_and_lines_closed() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().view2d.snap = false;
    let id = h.state().doc.vectors[0].id;
    h.state_mut().selected = vec![id];
    h.state_mut().tool = crate::ui::app::Tool2::Nodes;
    h.run();
    click(&mut h, "Make it a curve with points");
    let anchors = |h: &Harness<'static, App>, id: u64| match &h.state().doc.vectors.iter().find(|v| v.id == id).unwrap().prim {
        Prim::Bezier { anchors, closed } => (anchors.clone(), *closed),
        _ => panic!("a curve"),
    };
    // A box around the two bottom corners picks them.
    let (lo, hi) = box_of(&h, id);
    let a = h.state().to_screen([lo[0] - 0.3, lo[1] - 0.3]);
    let b = h.state().to_screen([hi[0] + 0.3, lo[1] + 0.3]);
    drag(&mut h, a, b);
    assert_eq!(h.state().live_picked_nodes().len(), 2, "{:?}", h.state().picked_nodes);
    // The right arrow moves them, and only them.
    h.key_press(egui::Key::ArrowRight);
    h.run();
    let (pts, _) = anchors(&h, id);
    let moved = pts.iter().filter(|p| p.at[1] < lo[1] + 1e-9 && p.at[0] > lo[0] + 1e-9).count();
    assert_eq!(moved, 2, "{pts:?}");
    assert!(pts.iter().any(|p| (p.at[0] - lo[0]).abs() < 1e-9 && (p.at[1] - hi[1]).abs() < 1e-9), "the top left stays");
    // The closed square opened at one picked point: it starts and ends there.
    h.state_mut().picked_nodes = vec![(id, 1)];
    h.run();
    click(&mut h, "Cut at the point");
    let (pts, closed) = anchors(&h, id);
    assert!(!closed && pts.len() == 5 && pts[0].at == pts[4].at);
    // Cut again in the middle of the open line: two shapes.
    h.state_mut().picked_nodes = vec![(id, 2)];
    h.run();
    click(&mut h, "Cut at the point");
    assert_eq!(h.state().doc.vectors.len(), 2);
    let other = h.state().doc.vectors[1].id;
    assert_eq!(anchors(&h, id).0.len(), 3);
    assert_eq!(anchors(&h, other).0.len(), 3);
    // One of them closed, then opened again.
    h.state_mut().selected = vec![id];
    h.run();
    click(&mut h, "Close the line");
    assert!(anchors(&h, id).1);
    click(&mut h, "Open the line");
    assert!(!anchors(&h, id).1);
}

/// The person's request: the constraints panel made clearer. Each rule says what it ties, the
/// measures and relations are apart, the line colours are explained, and the angle rule is a tile.
#[test]
fn the_rules_list_says_what_each_rule_ties() {
    use crate::ui::drawing::constraints::{DimMode, Elem, Kind};
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let plate = h.state_mut().doc.add_vector(
        vec![crate::geom::Path::closed(crate::geom::rect([200.0, 200.0], 280.0, 200.0, 0.0))],
        Prim::Rect { c: [200.0, 200.0], w: 280.0, h: 200.0, corner: 0.0 },
    );
    let c = Prim::Circle { c: [200.0, 200.0], r: 40.0 };
    let hole = h.state_mut().doc.add_vector(c.paths(), c);
    h.state_mut().add_constraint(Kind::Horizontal, vec![Elem::Seg { v: plate, path: 0, seg: 0 }]);
    h.state_mut().make_dimension(&[Elem::Round { v: hole }], DimMode::Smart);
    h.state_mut().dim.edit = None;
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
    assert!(matches!(&h.state().left, LeftForm::Xform(f) if f.constraint == Some(Kind::Angle)));
    assert_eq!(h.state().shape_label(hole), "Circle 1");
}

/// The person's report: opening the rules window made the selected shape's card disappear. The
/// card stays, and the windows of that corner open beside it rather than over it.
#[test]
fn the_selection_card_stays_beside_the_rules_window() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().persona = crate::ui::app::Persona::Design;
    h.state_mut().rules.open = true;
    h.run();
    h.run();
    let card = h.get_by_label_contains("Selected shape").rect();
    let window = h.get_by_label_contains("Rules in this drawing (").rect();
    assert!(window.right() <= card.left() + 1.0, "the window beside the card: {window:?} {card:?}");
}

/// The person's report: the arc of an angle dimension was drawn outside the corner. It sits between
/// the two lines, whichever way they were drawn.
#[test]
fn an_angle_arc_sits_between_its_lines() {
    use crate::ui::drawing::constraints::{Elem, Kind};
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    // A corner at (100, 100): one line going right from it, the other coming up to it from below.
    let right = h.state_mut().doc.add_vector(vec![crate::geom::Path::open(vec![[100.0, 100.0], [200.0, 100.0]])], Prim::Free);
    let down = h.state_mut().doc.add_vector(vec![crate::geom::Path::open(vec![[100.0, 0.0], [100.0, 100.0]])], Prim::Free);
    for (a, b) in [(right, down), (down, right)] {
        h.state_mut().doc.constraints.clear();
        assert!(h.state_mut().add_constraint(Kind::Angle, vec![Elem::Seg { v: a, path: 0, seg: 0 }, Elem::Seg { v: b, path: 0, seg: 0 }]));
        h.run();
        let c = h.state().doc.constraints[0].clone();
        assert!((h.state().shown_value(&c) - 90.0).abs() < 1e-6, "{}", c.value);
        let parts = h.state().dim_parts(&c).unwrap();
        let corner = h.state().to_screen([100.0, 100.0]);
        // Every point of the arc to the right of the corner and below it on the screen.
        for (p, q) in &parts.lines {
            for pt in [p, q] {
                assert!(pt.x >= corner.x - 0.5 && pt.y >= corner.y - 0.5, "{pt:?} vs corner {corner:?}");
            }
        }
        assert!(parts.label.x > corner.x && parts.label.y > corner.y);
    }
}

/// An angle dimension shows the angle seen between its lines where they meet (52°, not 128°), and
/// a value typed there turns the lines to it, whichever way they were drawn.
#[test]
fn an_angle_shows_and_takes_the_angle_seen() {
    use crate::ui::drawing::constraints::{Elem, Kind};
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let a = h.state_mut().doc.add_vector(vec![crate::geom::Path::open(vec![[100.0, 50.0], [130.0, 100.0]])], Prim::Free);
    let b = h.state_mut().doc.add_vector(vec![crate::geom::Path::open(vec![[100.0, 50.0], [140.0, 55.0]])], Prim::Free);
    let seg = |v| Elem::Seg { v, path: 0, seg: 0 };
    assert!(h.state_mut().add_constraint(Kind::Angle, vec![seg(a), seg(b)]));
    h.run();
    let seen = |h: &Harness<'static, App>| {
        let c = h.state().doc.constraints[0].clone();
        h.state().shown_value(&c)
    };
    let angle = |p: [f64; 2], q: [f64; 2]| (q[1] - p[1]).atan2(q[0] - p[0]);
    let between = (angle([100.0, 50.0], [130.0, 100.0]) - angle([100.0, 50.0], [140.0, 55.0])).to_degrees();
    assert!((seen(&h) - between).abs() < 1e-6, "{} vs {between}", seen(&h));
    let c = h.state().doc.constraints[0].clone();
    assert!(h.state().dim_parts(&c).unwrap().text.starts_with(&format!("{:.2}", between)));
    // Typed 30 as seen: the lines end up 30° apart at their corner.
    assert!(h.state_mut().set_dimension(0, 30.0));
    h.run();
    h.run();
    let pts = |id| h.state().doc.vectors.iter().find(|v| v.id == id).unwrap().paths[0].pts.clone();
    let (pa, pb) = (pts(a), pts(b));
    let now = (angle(pa[0], pa[1]) - angle(pb[0], pb[1])).to_degrees().abs();
    assert!((now - 30.0).abs() < 1e-3, "{now}");
    assert!((seen(&h) - 30.0).abs() < 1e-3);
}

/// How long a frame takes with a big drawing open, at rest and while the pointer moves:
/// cargo test --release time_a_frame -- --ignored --nocapture
#[test]
#[ignore = "timing probe: prints durations, run by hand; BURIN_CHOSEN_ONLY=1 stops after the first two"]
fn time_a_frame_with_a_big_drawing() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    for i in 0..5000 {
        let c = [0.1 + (i % 100) as f64 * 0.095, 0.1 + (i / 100) as f64 * 0.19];
        h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle(c, 0.04))], Prim::Free);
    }
    let time = |h: &mut Harness<'static, App>, what: &str| {
        for _ in 0..3 {
            h.step();
        }
        let start = std::time::Instant::now();
        for k in 0..20 {
            let at = h.state().to_screen([3.0 + k as f64 * 0.1, 5.0]);
            h.hover_at(at);
            h.step();
        }
        println!("{what}: {:.1} ms a frame", start.elapsed().as_secs_f64() * 1000.0 / 20.0);
    };
    time(&mut h, "5000 shapes");
    h.state_mut().select_all();
    time(&mut h, "all chosen");
    if std::env::var_os("BURIN_CHOSEN_ONLY").is_some() {
        return;
    }
    h.state_mut().selected.clear();
    h.state_mut().start_draw(crate::ui::app::DrawKind::Polyline);
    time(&mut h, "drawing a line");
    h.state_mut().left = LeftForm::None;
    h.state_mut().tool = crate::ui::app::Tool2::Nodes;
    time(&mut h, "node tool");
    h.state_mut().tool = crate::ui::app::Tool2::Select;
    h.state_mut().view2d.auto_fit = false;
    h.state_mut().view2d.scale *= 8.0;
    time(&mut h, "zoomed in");
    h.state_mut().view2d.auto_fit = true;
    h.state_mut().select_all();
    h.state_mut().start_op(crate::cam::toolpath::OpKind::Pocket);
    time(&mut h, "toolpath form");
    // Its toolpath for a few of them.
    h.state_mut().selected.truncate(100);
    if let RightMode::Op { op, .. } = &mut h.state_mut().right {
        op.tool.dia = 0.05;
        op.stepover = 0.02;
    }
    h.state_mut().calculate_op();
    h.state_mut().selected.clear();
    h.state_mut().view3d = false;
    time(&mut h, "its toolpath shown");
    h.state_mut().view3d = true;
    time(&mut h, "3D view");
}

#[test]
fn dragging_inside_a_rectangles_corner_rounds_it() {
    let (mut h, id) = job_with_shape(Prim::Rect { c: [5.0, 5.0], w: 6.0, h: 4.0, corner: 0.0 });
    let corner = |h: &Harness<'static, App>| match h.state().doc.vectors.iter().find(|v| v.id == id).unwrap().prim {
        Prim::Rect { corner, .. } => corner,
        _ => panic!("no longer a rectangle"),
    };
    assert!(h.state().corner_handles().is_empty(), "none until the handles show");
    h.state_mut().handles_on = Some(vec![id]);
    h.run();
    let handles = h.state().corner_handles();
    let scale = h.state().view2d.scale;
    // The top right one, inwards: down and to the left.
    drag(&mut h, handles[2], handles[2] + vec2(-scale, scale));
    assert!((corner(&h) - 1.0).abs() < 0.04, "rounded by {}", corner(&h));
    // As far as the shorter side allows.
    let handles = h.state().corner_handles();
    drag(&mut h, handles[0], handles[0] + vec2(3.0 * scale, -3.0 * scale));
    assert_eq!(corner(&h), 2.0);
    // And back to square, each drag its own undo step.
    let handles = h.state().corner_handles();
    drag(&mut h, handles[0], handles[0] + vec2(-3.0 * scale, 3.0 * scale));
    assert_eq!(corner(&h), 0.0);
    click(&mut h, "Undo");
    assert_eq!(corner(&h), 2.0);
    click(&mut h, "Undo");
    click(&mut h, "Undo");
    assert_eq!(corner(&h), 0.0);
}

#[test]
fn an_open_rectangle_form_follows_its_corners_being_dragged() {
    let (mut h, id) = job_with_shape(Prim::Rect { c: [5.0, 5.0], w: 6.0, h: 4.0, corner: 0.0 });
    let shape = h.state().doc.vectors[0].clone();
    let mut form = crate::ui::app::DrawForm::new(crate::ui::app::DrawKind::Rect, &h.state().doc.job);
    assert!(form.load_shape(&shape));
    form.editing = Some(id);
    form.formulas.insert("corner".into(), "1/4".into());
    h.state_mut().left = LeftForm::Draw(form);
    h.run();
    let handles = h.state().corner_handles();
    let scale = h.state().view2d.scale;
    drag(&mut h, handles[1], handles[1] + vec2(-0.5 * scale, -0.5 * scale));
    assert_eq!(h.state().doc.vectors.len(), 1, "no new shape drawn");
    let LeftForm::Draw(f) = &h.state().left else { panic!("the form closed") };
    assert!((f.corner - 0.5).abs() < 0.04, "{}", f.corner);
    assert_eq!(f.editing, Some(id));
    assert!(f.formulas.get("corner").is_none_or(|sum| sum.is_empty()), "its sum no longer holds: {:?}", f.formulas);
}

#[test]
fn a_stretch_of_line_is_dragged_whole_with_the_node_tool() {
    let (mut h, id) = job_with_shape(Prim::Rect { c: [5.0, 5.0], w: 6.0, h: 4.0, corner: 0.0 });
    h.state_mut().tool = crate::ui::app::Tool2::Nodes;
    h.run();
    // The right side of the rectangle, one unit to the right: the two others stretch with it.
    let (from, to) = (h.state().to_screen([8.0, 5.5]), h.state().to_screen([9.0, 5.5]));
    drag(&mut h, from, to);
    let (lo, hi) = box_of(&h, id);
    assert!((lo[0] - 2.0).abs() < 1e-9 && (hi[0] - 9.0).abs() < 0.02 && is_square(h.state(), id), "{lo:?} {hi:?}");
    click(&mut h, "Undo");
    assert!((box_of(&h, id).1[0] - 8.0).abs() < 1e-9);
    // As a curve with points: the same, and Alt bends it, its ends staying.
    click(&mut h, "Make it a curve with points");
    let (from, to) = (h.state().to_screen([5.0, 7.0]), h.state().to_screen([5.0, 8.0]));
    drag(&mut h, from, to);
    assert!((box_of(&h, id).1[1] - 8.0).abs() < 0.02);
    let ends = |h: &Harness<'static, App>| match &h.state().doc.vectors[0].prim {
        Prim::Bezier { anchors, .. } => anchors.iter().map(|a| a.at).collect::<Vec<_>>(),
        _ => panic!("a curve"),
    };
    let before = ends(&h);
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::ALT));
    let (from, to) = (h.state().to_screen([5.0, 8.0]), h.state().to_screen([5.0, 9.0]));
    drag(&mut h, from, to);
    assert_eq!(ends(&h), before, "bent, its ends stay");
    let top = box_of(&h, id).1[1];
    assert!(top > 8.5 && top < 9.1, "bent up to the pointer: {top}");
}

#[test]
fn two_ends_picked_join_into_one_line() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let curve = |p: [f64; 2], q: [f64; 2]| Prim::Bezier {
        anchors: vec![crate::bezier::Anchor::corner(p), crate::bezier::Anchor::corner(q)],
        closed: false,
    };
    for prim in [curve([2.0, 2.0], [6.0, 2.0]), curve([2.0, 5.0], [6.0, 5.0])] {
        h.state_mut().doc.add_vector(prim.paths(), prim);
    }
    let ids: Vec<u64> = h.state().doc.vectors.iter().map(|v| v.id).collect();
    h.state_mut().selected = vec![ids[0]];
    h.state_mut().tool = crate::ui::app::Tool2::Nodes;
    h.run();
    // The right end of the first, then (Shift) the other line and its right end.
    let at = h.state().to_screen([6.0, 2.0]);
    click_at(&mut h, at);
    let shift_click = |h: &mut Harness<'static, App>, p: [f64; 2]| {
        let at = h.state().to_screen(p);
        h.event(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
        click_at(h, at);
        h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
        h.run();
    };
    shift_click(&mut h, [4.0, 5.0]);
    assert_eq!(h.state().selected, ids, "both lines are being edited");
    h.state_mut().picked_nodes.push((ids[1], 1));
    h.run();
    click(&mut h, "Join the ends with a straight line");
    assert_eq!(h.state().doc.vectors.len(), 1);
    let pts = h.state().doc.vectors[0].paths[0].pts.clone();
    assert_eq!(pts, [[2.0, 2.0], [6.0, 2.0], [6.0, 5.0], [2.0, 5.0]]);
    // Its own two ends close it, from the right-click menu.
    h.state_mut().picked_nodes = vec![(ids[0], 0), (ids[0], 3)];
    h.run();
    click(&mut h, "Join the ends with a straight line");
    assert!(h.state().doc.vectors[0].paths[0].closed);
    assert!(h.state().ends_to_join().is_none());
}

#[test]
fn a_shape_form_leads_straight_to_its_points() {
    let (mut h, id) = job_with_shape(Prim::Circle { c: [5.0, 5.0], r: 2.0 });
    click(&mut h, "Draw circle");
    click(&mut h, "Edit its points");
    assert!(h.state().tool == crate::ui::app::Tool2::Nodes && matches!(h.state().left, LeftForm::None));
    assert_eq!(h.state().selected, [id]);
    let Prim::Bezier { anchors, closed: true } = &h.state().doc.vectors[0].prim else { panic!("a curve with points") };
    assert!(anchors.len() <= 8, "{} points", anchors.len());
    // The N key does the same from the form.
    click(&mut h, "Undo");
    h.state_mut().tool = crate::ui::app::Tool2::Select;
    h.run();
    click(&mut h, "Draw circle");
    h.key_press(egui::Key::N);
    h.run();
    assert!(matches!(h.state().doc.vectors[0].prim, Prim::Bezier { .. }) && h.state().tool == crate::ui::app::Tool2::Nodes);
}

#[test]
fn welding_a_text_joins_its_letters_and_keeps_their_insides() {
    let style = crate::fonts::TextStyle { spacing: 0.75, ..Default::default() };
    let (mut h, id) = job_with_shape(Prim::Text { at: [1.0, 4.0], height: 2.0, text: "BOB".into(), style });
    let area = |paths: &[crate::geom::Path]| crate::geom::bbox(paths).unwrap();
    let before = h.state().doc.vectors[0].paths.clone();
    assert_eq!(before.len(), 3 + 5, "three letters with five insides");
    click(&mut h, "Weld shapes");
    let after = h.state().doc.vectors[0].paths.clone();
    assert_eq!(h.state().doc.vectors.len(), 1);
    assert_ne!(h.state().doc.vectors[0].id, id);
    let turned = |sign: f64| after.iter().filter(|p| crate::geom::signed_area(&p.pts) * sign > 0.0).count();
    let (outer, inner) = (turned(1.0).min(turned(-1.0)), turned(1.0).max(turned(-1.0)));
    assert!(outer < 3 && inner >= 5, "{outer} outlines, {inner} insides");
    let ((a, b), (c, d)) = (area(&before), area(&after));
    assert!((a[0] - c[0]).abs() < 1e-3 && (b[0] - d[0]).abs() < 1e-3, "no bigger, no smaller");
    // Its letters as separate shapes in a group weld the same way.
    click(&mut h, "Undo");
    h.state_mut().selected = vec![id];
    h.state_mut().text_to_curves();
    h.run();
    click(&mut h, "Weld shapes");
    assert_eq!(h.state().doc.vectors[0].paths.len(), after.len());
}

#[test]
fn a_dimensions_handles_move_its_ends_its_line_and_its_text() {
    use crate::ui::drawing::dimhandle::Grip;
    let (mut h, _) = job_with_shape(Prim::Rect { c: [5.0, 4.0], w: 6.0, h: 4.0, corner: 0.0 });
    let f = crate::ui::app::XformForm::new(crate::ui::app::Xform::Dimension, &h.state().doc.job);
    h.state_mut().add_dimension([2.0, 6.0], [8.0, 6.0], crate::ui::drawing::edit::DimKind::Length, &f);
    h.run();
    let grip = |h: &Harness<'static, App>, g: Grip| h.state().dimension_handles().into_iter().find(|(k, _)| *k == g).unwrap().1;
    let line = |h: &Harness<'static, App>| h.state().doc.vectors[1].paths[2].pts.clone();
    let scale = h.state().view2d.scale;
    // Its line, further out.
    let before = line(&h);
    let at = grip(&h, Grip::Line);
    drag(&mut h, at, at + vec2(0.0, -scale));
    let after = line(&h);
    assert!((after[0][1] - before[0][1] - 1.0).abs() < 0.1, "{before:?} {after:?}");
    // An end, caught on the rectangle's top left corner from its right one.
    let (at, to) = (grip(&h, Grip::To), h.state().to_screen([5.0, 6.0]));
    drag(&mut h, at, to);
    let pts = line(&h);
    assert!((pts[1][0] - 5.0).abs() < 0.05, "{pts:?}");
    // Its text alone.
    let (kept, at) = (line(&h), grip(&h, Grip::Text));
    drag(&mut h, at, at + vec2(scale, 0.0));
    assert_eq!(line(&h), kept);
    let moved = grip(&h, Grip::Text).x - at.x;
    assert!((moved - scale).abs() < 4.0, "{moved}");
    // Each drag its own undo step.
    for _ in 0..3 {
        click(&mut h, "Undo");
    }
    assert_eq!(line(&h), before);
}

/// A text set in the middle of a flat line, chosen: the job, the text and the line.
fn text_on_a_line() -> (Harness<'static, App>, u64, u64) {
    let text = Prim::Text { at: [1.0, 1.0], height: 0.5, text: "AB".into(), style: Default::default() };
    let (mut h, id) = job_with_shape(text);
    let a = h.state_mut();
    (a.view2d.snap, a.view2d.snap_shapes) = (false, false);
    let line = a.doc.add_vector(vec![crate::geom::Path::open(vec![[2.0, 6.0], [10.0, 6.0]])], Prim::Free);
    a.selected = vec![id, line];
    a.start_xform(Xform::TextOnCurve);
    if let LeftForm::Xform(f) = &mut a.left {
        (f.anchor, f.distance) = (Datum::Centre, 0.0);
    }
    a.apply_xform();
    h.run();
    assert_eq!(h.state().selected, vec![id], "ready to be changed");
    (h, id, line)
}

fn middle_of(h: &Harness<'static, App>, id: u64) -> [f64; 2] {
    let (lo, hi) = box_of(h, id);
    [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0]
}

#[test]
fn a_text_on_a_curve_slides_by_its_handle_and_comes_off() {
    let (mut h, id, _) = text_on_a_line();
    assert!((middle_of(&h, id)[0] - 6.0).abs() < 0.2);
    let (from, to) = (h.state().to_screen([6.0, 6.0]), h.state().to_screen([8.0, 6.0]));
    drag(&mut h, from, to);
    assert!((middle_of(&h, id)[0] - 8.0).abs() < 0.2, "{:?}", middle_of(&h, id));
    h.run_steps(3);
    assert!((middle_of(&h, id)[0] - 8.0).abs() < 0.2, "the form leaves it there");
    click(&mut h, "Undo");
    h.run_steps(3);
    assert!((middle_of(&h, id)[0] - 6.0).abs() < 0.2, "one step of undo, that the form doesn't do again");
    click(&mut h, "Take the text off the curve");
    let v = h.state().doc.vectors.iter().find(|v| v.id == id).unwrap();
    assert!(matches!(&v.prim, Prim::Text { text, at, .. } if text == "AB" && *at == [1.0, 1.0]) && v.on_curve.is_none());
}

#[test]
fn a_text_follows_its_curve_unless_it_was_changed_on_its_own() {
    let (mut h, id, line) = text_on_a_line();
    let up = |h: &mut Harness<'static, App>, ids: &[u64]| {
        for v in h.state_mut().doc.vectors.iter_mut().filter(|v| ids.contains(&v.id)) {
            for p in v.paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
                p[1] += 1.0;
            }
        }
        h.run_steps(2);
    };
    let before = middle_of(&h, id)[1];
    up(&mut h, &[line]);
    assert!((middle_of(&h, id)[1] - before - 1.0).abs() < 1e-6, "it follows");
    up(&mut h, &[line, id]);
    assert!((middle_of(&h, id)[1] - before - 2.0).abs() < 1e-6, "moved together, it isn't moved twice");
    let on = |h: &Harness<'static, App>| h.state().doc.vectors.iter().any(|v| v.id == id && v.on_curve.is_some());
    assert!(on(&h));
    up(&mut h, &[id]);
    up(&mut h, &[id]);
    up(&mut h, &[line]);
    assert!((middle_of(&h, id)[1] - before - 4.0).abs() < 1e-6 && !on(&h), "it stays where it was put");
}

/// A picture chosen with a click is moved by its middle, sized by a corner and turned by the round
/// handle, and Delete takes it off.
#[test]
fn a_picture_is_moved_sized_and_turned_by_its_handles() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let img = crate::ui::drawing::bitmap::Image { w: 20, h: 10, rgba: std::sync::Arc::new(vec![120; 800]) };
    h.state_mut().place_bitmap("photo".into(), "photo".into(), img);
    h.state_mut().doc.bitmaps[0].width = 4.0;
    h.state_mut().doc.bitmaps[0].at = [3.0, 4.0];
    h.run();
    let at = |h: &Harness<'static, App>, p: [f64; 2]| h.state().to_screen(p);
    let p = at(&h, [3.5, 4.5]);
    click_at(&mut h, p);
    assert_eq!(h.state().pictures.chosen, Some(0));
    let (from, to) = (at(&h, [5.0, 5.0]), at(&h, [4.0, 6.0]));
    drag(&mut h, from, to);
    let b = h.state().doc.bitmaps[0].clone();
    assert!((b.at[0] - 2.0).abs() < 0.1 && (b.at[1] - 5.0).abs() < 0.1, "{:?}", b.at);
    // Its top right corner, half as far from the bottom left one.
    let corner = |h: &Harness<'static, App>, k: usize| at(h, h.state().doc.bitmaps[0].corners(h.state().picture_tall(0).unwrap())[k]);
    let (from, to) = (corner(&h, 2), corner(&h, 0).lerp(corner(&h, 2), 0.5));
    drag(&mut h, from, to);
    let c = h.state().doc.bitmaps[0].clone();
    assert!((c.width - 2.0).abs() < 0.1 && (c.at[0] - b.at[0]).abs() < 1e-6, "{c:?}");
    // A quarter turn, anticlockwise: from above its top to the left of it.
    let middle = corner(&h, 0).lerp(corner(&h, 2), 0.5);
    let up = corner(&h, 2).lerp(corner(&h, 3), 0.5) - egui::vec2(0.0, 26.0);
    drag(&mut h, up, middle + egui::vec2(up.y - middle.y, 0.0));
    let angle = h.state().doc.bitmaps[0].angle;
    assert!((angle - 90.0).abs() < 3.0, "{angle}");
    // What's carved or traced from it turns with it.
    assert_eq!(h.state_mut().photo_source(0).map(|p| p.angle), Some(angle));
    h.state_mut().do_undo();
    assert_eq!(h.state().doc.bitmaps[0].angle, 0.0);
    h.key_press(egui::Key::Delete);
    h.run();
    assert!(h.state().doc.bitmaps.is_empty());
}

#[test]
fn a_turned_shape_keeps_its_own_box() {
    let (mut h, id) = job_with_shape(Prim::Rect { c: [5.0, 5.0], w: 4.0, h: 2.0, corner: 0.0 });
    h.state_mut().turn_selected(30.0);
    h.state_mut().handles_on = Some(vec![id]);
    h.run();
    let size = |h: &Harness<'static, App>| {
        let b = h.state().turned_box().unwrap();
        (b.angle.round(), ((b.hi[0] - b.lo[0]) * 1e4).round() / 1e4, ((b.hi[1] - b.lo[1]) * 1e4).round() / 1e4)
    };
    assert_eq!(size(&h), (30.0, 4.0, 2.0));
    // Its right side pulled out along its own turn: longer, and still a rectangle.
    let (at, _) = h.state().handle_rects()[5];
    let out = egui::vec2(30f32.to_radians().cos(), -30f32.to_radians().sin());
    drag(&mut h, at, at + out * 60.0);
    let (angle, w, tall) = size(&h);
    assert!(angle == 30.0 && w > 4.1 && tall == 2.0, "{angle} {w} {tall}");
    let p = h.state().doc.vectors[0].paths[0].pts.clone();
    let side = |a: usize, b: usize| [p[b][0] - p[a][0], p[b][1] - p[a][1]];
    let (u, v) = (side(0, 1), side(1, 2));
    assert!((u[0] * v[0] + u[1] * v[1]).abs() < 1e-6, "its corners are square");

    // The size form gives the rectangle's own width, and mirrors within the box.
    let a = h.state_mut();
    let mut f = crate::ui::app::XformForm::new(Xform::Scale, &a.doc.job);
    (f.sx, f.sy, f.keep_ratio) = (50.0, 100.0, false);
    a.left = LeftForm::Xform(f);
    a.apply_xform();
    let half = size(&h);
    assert!(half.0 == 30.0 && (half.1 - w / 2.0).abs() < 1e-3 && half.2 == 2.0, "{half:?}");
    let b = h.state().box_turned().unwrap();
    h.state_mut().mirror_in_box(b, true, None, false);
    assert_eq!(size(&h), half);
    // It's kept in the project, and can be set straight.
    let again = crate::ui::app::Doc::from_text(&h.state().doc.to_text().unwrap()).unwrap();
    assert!((again.vectors[0].turn - 30.0).abs() < 1e-6);
    h.state_mut().straighten_box();
    assert_eq!(size(&h).0, 0.0);
    // Stretched along the sheet instead it slants: its box is the sheet's again.
    h.state_mut().doc.vectors[0].turn = 30.0;
    h.state_mut().map_selected(|p| [p[0] * 2.0, p[1]]);
    assert_eq!(h.state().doc.vectors[0].turn, 0.0);
}

/// A shaky hand: at the end of a string the pen draws a steadier line.
#[test]
fn the_pencil_on_a_string_draws_a_steady_line() {
    let mut rough = Vec::new();
    for string in [0.0, 40.0] {
        let mut h = harness();
        click(&mut h, "Start a new project");
        click(&mut h, "OK");
        h.state_mut().view2d.snap = false;
        h.state_mut().tool = crate::ui::app::Tool2::Pencil;
        (h.state_mut().pencil.fidelity, h.state_mut().pencil.string_px) = (0.5, string);
        h.run();
        let shaky: Vec<Pos2> =
            (0..=60).map(|i| h.state().to_screen([2.0 + i as f64 * 0.1, 5.0]) + vec2(0.0, if i % 2 == 0 { 5.0 } else { -5.0 })).collect();
        h.hover_at(shaky[0]);
        h.run();
        h.drag_at(shaky[0]);
        h.step();
        for p in &shaky[1..] {
            h.hover_at(*p);
            h.step();
        }
        h.drop_at(*shaky.last().unwrap());
        h.run();
        let line = &h.state().doc.vectors[0].paths[0].pts;
        assert!(line.len() > 2);
        rough.push(line.windows(2).map(|w| (w[1][1] - w[0][1]).abs()).sum::<f64>());
    }
    assert!(rough[1] < rough[0] * 0.4, "{rough:?}");
}

/// A wrong word of a text is listed under it, and put right with a click.
#[test]
fn a_wrong_word_is_put_right() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().start_draw(crate::ui::app::DrawKind::Text);
    let set = |h: &mut Harness<'static, App>, text: &str| {
        if let LeftForm::Draw(f) = &mut h.state_mut().left {
            f.text = text.into();
        }
        h.run();
    };
    set(&mut h, "Le bios sec");
    assert!(h.query_by_label("It is right").is_none(), "no dictionary, nothing said to be wrong");
    let book = crate::spelling::Speller::parse(b"TRY abios", "3\nbois\nle\nsec".as_bytes()).unwrap();
    h.state_mut().spelling.book = Some(("test".into(), Ok(book)));
    h.run();
    click(&mut h, "bois");
    assert!(matches!(&h.state().left, LeftForm::Draw(f) if f.text == "Le bois sec"));
    assert!(h.query_by_label("It is right").is_none());
    // A word that's right all the same is kept.
    set(&mut h, "Le Xylo sec");
    click(&mut h, "It is right");
    h.run();
    assert!(h.query_by_label("It is right").is_none() && h.state().spelling.kept.own == ["Xylo"]);
}
