//! Selecting: clicks, boxes, the selection card, copies ready to move.

use super::*;

#[test]
fn select_move_and_undo_with_the_mouse() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    click(&mut h, "Draw rectangle");
    let (a, b) = {
        let s = h.state();
        (s.drawing.view2d.camera.to_screen([2.0, 2.0]), s.drawing.view2d.camera.to_screen([4.0, 3.0]))
    };
    drag(&mut h, a, b);
    assert_eq!(h.state().work.doc.vectors.len(), 1);
    click(&mut h, "Close");

    // Click on empty sheet clears, click on the edge selects.
    let empty = h.state().drawing.view2d.camera.to_screen([8.0, 8.0]);
    click_at(&mut h, empty);
    assert!(h.state().work.selection.shapes.is_empty());
    let edge = h.state().drawing.view2d.camera.to_screen([3.0, 2.0]);
    click_at(&mut h, edge);
    assert_eq!(h.state().work.selection.shapes.len(), 1);
    // A second click shows its handles: only then can it be dragged.
    click_at(&mut h, edge);
    assert!(h.state().work.selection.handles_on.is_some());

    // Drag it by one unit to the right.
    let (from, to) = {
        let s = h.state();
        (s.drawing.view2d.camera.to_screen([2.5, 2.0]), s.drawing.view2d.camera.to_screen([3.5, 2.0]))
    };
    drag(&mut h, from, to);
    let (lo, _) = h.state().work.selected_bbox().unwrap();
    assert!((lo[0] - 3.0).abs() < 0.03, "moved to {lo:?}");

    click(&mut h, "Undo");
    let (lo, _) = h.state().work.selected_bbox().unwrap();
    assert!((lo[0] - 2.0).abs() < 0.03, "undo put it back, {lo:?}");
}

#[test]
fn left_to_right_takes_only_what_is_wholly_inside() {
    let (mut h, square, _) = box_setup();
    box_drag(&mut h, [3.5, 3.5], [5.0, 7.0]);
    assert!(h.state().work.selection.shapes.is_empty(), "half of the square is outside the box");
    box_drag(&mut h, [3.5, 3.5], [6.5, 7.0]);
    assert_eq!(h.state().work.selection.shapes, vec![square]);
}

#[test]
fn right_to_left_also_takes_what_it_touches() {
    let (mut h, square, _) = box_setup();
    box_drag(&mut h, [5.0, 7.0], [3.5, 3.5]);
    assert_eq!(h.state().work.selection.shapes, vec![square], "the box only reaches part of the square");
}

#[test]
fn only_left_and_right_decide_not_up_and_down() {
    let (mut h, square, _) = box_setup();
    box_drag(&mut h, [5.0, 3.5], [3.5, 7.0]);
    assert_eq!(h.state().work.selection.shapes, vec![square], "right to left, going up");
    box_drag(&mut h, [3.5, 7.0], [5.0, 3.5]);
    assert!(h.state().work.selection.shapes.is_empty(), "left to right, going down");
}

#[test]
fn a_line_passing_through_the_box_counts_as_touching_with_its_ends_outside() {
    let (mut h, _, line) = box_setup();
    box_drag(&mut h, [6.0, 8.5], [5.0, 7.5]);
    assert_eq!(h.state().work.selection.shapes, vec![line]);
    box_drag(&mut h, [5.0, 8.5], [6.0, 7.5]);
    assert!(h.state().work.selection.shapes.is_empty(), "left to right, the line isn't inside");
}

#[test]
fn a_box_from_inside_a_shape_selects_what_is_within_and_leaves_the_outer_shape_alone() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().drawing.view2d.snap = false;
    h.state_mut().work.selection.shapes.clear();
    let panel =
        h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([5.0, 5.0], 8.0, 8.0, 0.0))], Prim::Free);
    let hole = h.state().work.doc.vectors[0].id();
    h.run();
    let before = crate::geom::bbox(&h.state().work.doc.vectors[1].paths).unwrap();
    // Starting inside the panel, in both directions, with its outline out of reach.
    box_drag(&mut h, [7.0, 7.0], [3.5, 3.5]);
    assert_eq!(h.state().work.selection.shapes, vec![hole]);
    assert_eq!(crate::geom::bbox(&h.state().work.doc.vectors[1].paths).unwrap(), before, "the panel didn't move");
    assert!(!h.state().work.selection.shapes.contains(&panel));
    h.state_mut().work.selection.shapes.clear();
    h.run();
    box_drag(&mut h, [3.5, 3.5], [7.0, 7.0]);
    assert_eq!(h.state().work.selection.shapes, vec![hole]);
    // A click inside it still selects it, and once its handles show it can be dragged from inside.
    h.state_mut().work.selection.shapes = vec![panel];
    h.state_mut().work.selection.handles_on = Some(vec![panel]);
    h.run();
    box_drag(&mut h, [2.0, 2.0], [2.5, 2.0]);
    let after = crate::geom::bbox(&h.state().work.doc.vectors[1].paths).unwrap();
    assert!((after.0[0] - before.0[0] - 0.5).abs() < 0.05, "{after:?}");
}

#[test]
fn locked_and_hidden_layers_stay_out_and_shift_adds_without_repeating() {
    let (mut h, square, line) = box_setup();
    box_drag(&mut h, [3.5, 3.5], [6.5, 6.5]);
    assert_eq!(h.state().work.selection.shapes, vec![square]);
    h.state_mut().work.doc.layers[0].locked = true;
    h.state_mut().work.selection.shapes.clear();
    h.run();
    box_drag(&mut h, [0.5, 0.5], [9.5, 9.5]);
    assert!(h.state().work.selection.shapes.is_empty(), "locked");
    h.state_mut().work.doc.layers[0].locked = false;
    h.state_mut().work.doc.layers[0].visible = false;
    h.run();
    box_drag(&mut h, [9.5, 9.5], [0.5, 0.5]);
    assert!(h.state().work.selection.shapes.is_empty(), "hidden");
    h.state_mut().work.doc.layers[0].visible = true;
    h.state_mut().work.selection.shapes = vec![square];
    h.run();
    let (a, b) = (h.state().drawing.view2d.camera.to_screen([3.5, 3.5]), h.state().drawing.view2d.camera.to_screen([6.5, 6.5]));
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
    h.run();
    drag(&mut h, a, b);
    assert_eq!(h.state().work.selection.shapes, vec![square], "already selected: not listed twice");
    // Shift keeps what was selected while adding more.
    box_drag(&mut h, [0.5, 7.5], [9.5, 8.5]);
    assert_eq!(h.state().work.selection.shapes, vec![square, line]);
}

#[test]
fn a_click_on_one_of_several_selected_shapes_keeps_them_all() {
    let mut h = job_with_square([5.0, 5.0]);
    let first = h.state().work.doc.vectors[0].id();
    let second = {
        let a = h.state_mut();
        let mut copy = a.work.doc.vectors[0].clone();
        a.work.doc.renumber(&mut copy);
        let far = a.work.doc.job.width() / 4.0;
        copy.paths.iter_mut().flat_map(|p| p.pts.iter_mut()).for_each(|p| p[1] -= far);
        let id = copy.id();
        a.work.doc.vectors.push(copy);
        a.work.selection.shapes = vec![first, id];
        id
    };
    h.run();
    let edge = {
        let (lo, hi) = crate::geom::bbox(&h.state().work.doc.vectors[0].paths).unwrap();
        h.state().drawing.view2d.camera.to_screen([hi[0], (lo[1] + hi[1]) / 2.0])
    };
    click_at(&mut h, edge);
    assert_eq!(h.state().work.selection.shapes, [first, second]);
    assert_eq!(h.state().handle_rects().len(), 8);
}

#[test]
fn escape_drops_the_selection_only_from_the_select_tool() {
    let mut h = job_with_square([5.0, 5.0]);
    let id = h.state().work.doc.vectors[0].id();
    h.state_mut().work.selection.shapes = vec![id];
    h.state_mut().drawing.in_hand.tool = crate::ui::app::Tool2::Nodes;
    h.run();
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(h.state().drawing.in_hand.tool == crate::ui::app::Tool2::Select);
    assert_eq!(h.state().work.selection.shapes, [id], "it only left the other tool");
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(h.state().work.selection.shapes.is_empty());
}

#[test]
fn the_selection_card_shows_what_is_selected() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().layout.persona = crate::ui::app::Persona::Design;
    h.run();
    assert!(h.query_by_label_contains("Selected shape").is_none(), "nothing selected, no card");
    let id = h
        .state_mut()
        .work
        .doc
        .add_vector(vec![crate::geom::Path::closed(crate::geom::circle([5.0, 5.0], 1.0))], Prim::Circle { c: [5.0, 5.0], r: 1.0 });
    h.state_mut().work.selection.shapes = vec![id];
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
    let id = h.state().work.doc.vectors[0].id();
    h.state_mut().work.selection.shapes.clear();
    h.run();
    let box_of = |h: &Harness<'static, App>| crate::geom::bbox(&h.state().work.doc.vectors[0].paths).unwrap();
    let before = box_of(&h);
    // From the square's left edge, 2 inches to the right.
    let (from, to) = (h.state().drawing.view2d.camera.to_screen([4.0, 5.0]), h.state().drawing.view2d.camera.to_screen([6.0, 5.0]));
    drag(&mut h, from, to);
    assert_eq!(h.state().work.selection.shapes, vec![id], "the first drag selects it");
    assert_eq!(box_of(&h), before, "and doesn't move it");
    // Selected without its handles (the first mode): a drag still doesn't move it.
    drag(&mut h, from, to);
    assert_eq!(box_of(&h), before, "no move in the first selection mode");
    // A click on it shows its handles (the second mode); then a drag moves it.
    click_at(&mut h, from);
    assert_eq!(h.state().work.selection.handles_on.as_deref(), Some([id].as_slice()));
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
    let copy = h.state().work.doc.vectors[1].id();
    assert_eq!(h.state().work.selection.shapes, vec![copy]);
    assert_eq!(h.state().work.selection.handles_on.as_deref(), Some([copy].as_slice()), "its handles show at once");
    let box_of = |h: &Harness<'static, App>| crate::geom::bbox(&h.state().work.doc.vectors[1].paths).unwrap();
    let before = box_of(&h);
    let original = crate::geom::bbox(&h.state().work.doc.vectors[0].paths).unwrap();
    assert_eq!(before, original, "pasted in place");
    let edge = [before.0[0], (before.0[1] + before.1[1]) / 2.0];
    let (from, to) = (h.state().drawing.view2d.camera.to_screen(edge), h.state().drawing.view2d.camera.to_screen([edge[0], edge[1] - 2.0]));
    drag(&mut h, from, to);
    let after = box_of(&h);
    assert!((before.0[1] - after.0[1] - 2.0).abs() < 0.05, "the first drag moves the copy: {before:?} → {after:?}");
    assert_eq!(crate::geom::bbox(&h.state().work.doc.vectors[0].paths).unwrap(), original, "the original stays");
}

/// The person's report: shapes copied from several layers were all pasted on the active one.
/// Each copy keeps its own layer; one whose layer is gone goes on the active layer.
#[test]
fn a_pasted_copy_keeps_each_shapes_layer() {
    let mut h = job_with_square([5.0, 5.0]);
    let other = {
        let doc = &mut h.state_mut().work.doc;
        doc.layers.push(crate::project::Layer::named("Holes"));
        let other = doc.layers.len() - 1;
        let id = doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([1.0, 1.0], 1.0, 1.0, 0.0))], Prim::Free);
        doc.vectors.iter_mut().find(|v| v.id() == id).unwrap().layer = other;
        other
    };
    let all: Vec<u64> = h.state().work.doc.vectors.iter().map(|v| v.id()).collect();
    h.state_mut().work.selection.shapes = all;
    h.state_mut().copy_selected();
    h.state_mut().work.doc.active_layer = 0;
    h.state_mut().paste();
    h.run();
    let layers: Vec<usize> = h.state().work.doc.vectors[2..].iter().map(|v| v.layer).collect();
    assert_eq!(layers, vec![0, other], "each copy on its shape's layer");
    // A copy whose layer is gone, or locked, goes on the active layer.
    h.state_mut().work.doc.layers[other].locked = true;
    h.state_mut().paste();
    h.run();
    let layers: Vec<usize> = h.state().work.doc.vectors[4..].iter().map(|v| v.layer).collect();
    assert_eq!(layers, vec![0, 0], "a locked layer gives the active one");
}

/// The person's report: opening the rules window made the selected shape's card disappear. The
/// card stays, and the windows of that corner open beside it rather than over it.
#[test]
fn the_selection_card_stays_beside_the_rules_window() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().layout.persona = crate::ui::app::Persona::Design;
    h.state_mut().drawing.rules.open = true;
    h.run();
    h.run();
    let card = h.get_by_label_contains("Selected shape").rect();
    let window = h.get_by_label_contains("Rules in this drawing (").rect();
    assert!(window.right() <= card.left() + 1.0, "the window beside the card: {window:?} {card:?}");
}
