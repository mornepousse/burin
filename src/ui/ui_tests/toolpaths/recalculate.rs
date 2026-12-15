//! Toolpaths wait for Recalculate when their shapes or material change.

use super::*;

#[test]
fn toolpaths_wait_for_recalculate_when_a_shape_is_edited_this_way() {
    let (mut h, id) = job_with_shape(Prim::Circle { c: [5.0, 5.0], r: 1.0 });
    h.state_mut().start_op(crate::cam::toolpath::OpKind::Drill);
    h.state_mut().calculate_op();
    h.state_mut().machining.right = RightMode::List;
    h.state_mut().work.selection.shapes = vec![id];
    h.run();
    click(&mut h, "Draw circle");
    if let LeftForm::Draw(f) = &mut h.state_mut().drawing.in_hand.form {
        f.c = [7.0, 7.0];
    }
    h.run();
    click(&mut h, "Apply");
    let drilled = |h: &Harness<'static, App>| {
        h.state().work.doc.toolpaths[0].moves().iter().any(|m| !m.rapid && (m.p[0] - 7.0).abs() < 1e-6 && (m.p[1] - 7.0).abs() < 1e-6)
    };
    assert!(!drilled(&h), "nothing is worked out on its own");
    assert_eq!(h.state().machining.stale.behind, [0], "it's noted as out of date");
    h.state_mut().recalculate_all();
    h.run();
    assert!(drilled(&h), "the drill moved with the circle");
    assert!(h.state().machining.stale.behind.is_empty());
}

#[test]
fn a_toolpath_stays_as_it_is_when_its_shape_is_dragged_until_recalculate() {
    let mut h = square_with_profile();
    let before = cut_right_edge(&h);
    let id = h.state().work.doc.vectors[0].id();
    h.state_mut().work.selection.shapes = vec![id];
    h.state_mut().work.selection.handles_on = Some(vec![id]);
    h.run();
    let (from, to) = {
        let a = h.state();
        (a.drawing.view2d.camera.to_screen([4.0, 3.0]), a.drawing.view2d.camera.to_screen([6.0, 3.0]))
    };
    h.hover_at(from);
    h.run();
    h.drag_at(from);
    h.run();
    h.hover_at(to);
    h.run();
    h.drop_at(to);
    h.run();
    assert_eq!(cut_right_edge(&h), before, "moving a shape doesn't recalculate");
    assert_eq!(h.state().machining.stale.behind, [0]);
    assert!(h.state().work.notices.status.contains("no longer match"), "{}", h.state().work.notices.status);
    click(&mut h, "Recalculate all toolpaths");
    assert!((cut_right_edge(&h) - before - 2.0).abs() < 0.03, "{before} then {}", cut_right_edge(&h));
    assert!(h.state().work.notices.status.contains("Recalculated 1"), "{}", h.state().work.notices.status);
    assert!(h.state().machining.stale.behind.is_empty());
    // Undo brings the path back with the shape.
    h.state_mut().do_undo();
    h.run();
    assert!((cut_right_edge(&h) - before).abs() < 1e-9);
}

#[test]
fn a_toolpath_stays_as_it_is_after_any_other_change_of_its_shape() {
    let mut h = square_with_profile();
    let before = cut_right_edge(&h);
    // Changed from anywhere, not through a form the toolpaths are told about.
    for q in h.state_mut().work.doc.vectors[0].paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
        q[0] += 1.0;
    }
    h.run();
    assert_eq!(cut_right_edge(&h), before);
    assert_eq!(h.state().machining.stale.behind, [0]);
    click(&mut h, "Recalculate all toolpaths");
    assert!((cut_right_edge(&h) - before - 1.0).abs() < 0.03);
}

#[test]
fn recalculating_says_what_it_did_and_clears_the_old_carving() {
    let mut h = square_with_profile();
    h.state_mut().preview(vec![0]);
    h.state_mut().model3d.view.carve.anim.playing = false;
    assert!(h.state().model3d.view.carve.sim.is_some());
    h.run();
    click(&mut h, "Recalculate all toolpaths");
    assert!(h.state().work.notices.status.contains("Recalculated 1"), "{}", h.state().work.notices.status);
    assert!(h.state().model3d.view.carve.sim.is_none(), "the carving came from the old moves");
}

#[test]
fn a_carving_stays_until_its_toolpaths_are_recalculated() {
    let mut h = square_with_profile();
    h.state_mut().preview(vec![0]);
    h.state_mut().model3d.view.carve.anim.playing = false;
    h.run();
    assert!(h.state().model3d.view.carve.sim.is_some());
    for q in h.state_mut().work.doc.vectors[0].paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
        q[1] += 1.0;
    }
    h.run();
    assert!(h.state().model3d.view.carve.sim.is_some(), "its toolpath hasn't changed");
    h.state_mut().recalculate_all();
    h.run();
    assert!(h.state().model3d.view.carve.sim.is_none());
}

#[test]
fn an_unrelated_shape_leaves_the_toolpath_and_its_carving_alone() {
    let mut h = square_with_profile();
    h.state_mut().preview(vec![0]);
    h.state_mut().model3d.view.carve.anim.playing = false;
    h.run();
    let moves = h.state().work.doc.toolpaths[0].moves().clone();
    h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle([8.0, 8.0], 0.5))], Prim::Free);
    h.run();
    assert!(std::sync::Arc::ptr_eq(&moves, h.state().work.doc.toolpaths[0].moves()));
    assert!(h.state().model3d.view.carve.sim.is_some());
}

#[test]
fn a_toolpath_that_cannot_follow_says_so_when_recalculated() {
    let mut a = opened_with_toolpath("tp-cannot");
    a.work.doc.toolpaths[0].op.source.clear();
    let saved = a.work.doc.toolpaths[0].moves().clone();
    for q in a.work.doc.vectors.iter_mut().flat_map(|v| v.paths.iter_mut()).flat_map(|p| p.pts.iter_mut()) {
        q[0] += 5.0;
    }
    a.recalculate_all();
    a.recalculate_all();
    assert_eq!(saved, *a.work.doc.toolpaths[0].moves(), "kept, not silently emptied");
    assert!(a.work.notices.status.contains("can't follow"), "{}", a.work.notices.status);
}

#[test]
fn holding_an_arrow_is_one_undo_and_the_toolpath_stays() {
    let (mut h, _) = profile_of_square();
    let (x, cut, steps) = (square_left(&h), cut_right_edge(&h), h.state().work.undo.len());
    let down = |repeat: bool| Event::Key { key: Key::ArrowRight, physical_key: None, pressed: true, repeat, modifiers: Modifiers::NONE };
    h.event(down(false));
    h.run();
    for _ in 0..4 {
        h.event(down(true));
        h.run();
    }
    assert!((square_left(&h) - x - 0.25).abs() < 1e-9, "five steps");
    assert_eq!(cut_right_edge(&h), cut, "not while the key is held");
    assert!(h.state().machining.stale.behind.is_empty(), "nor is it even looked at yet");
    h.event(Event::Key { key: Key::ArrowRight, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE });
    h.run();
    assert_eq!(cut_right_edge(&h), cut, "nor on release");
    assert_eq!(h.state().machining.stale.behind, [0]);
    assert_eq!(h.state().work.undo.len(), steps + 1);
    h.state_mut().do_undo();
    h.run();
    assert_eq!(square_left(&h), x);
    assert!((cut_right_edge(&h) - cut).abs() < 1e-9);
}

#[test]
fn changing_the_material_asks_before_recalculating() {
    let mut h = square_with_profile();
    let moves = h.state().work.doc.toolpaths[0].moves().clone();
    // Nothing changed: nothing is asked, and nothing is worked out.
    let before = h.state().work.doc.clone();
    h.state_mut().material_accepted(&before);
    h.run();
    assert!(!h.state().machining.stale.ask);
    assert!(std::sync::Arc::ptr_eq(&moves, h.state().work.doc.toolpaths[0].moves()));
    // Thicker: it asks, and still hasn't worked anything out.
    let thicker = h.state().work.doc.job.thickness() + 0.1;
    h.state_mut().work.doc.job.set_thickness(thicker);
    h.state_mut().material_accepted(&before);
    h.run();
    assert!(h.state().machining.stale.ask);
    assert!(std::sync::Arc::ptr_eq(&moves, h.state().work.doc.toolpaths[0].moves()));
    click(&mut h, "Later");
    assert!(!h.state().machining.stale.ask);
    assert!(std::sync::Arc::ptr_eq(&moves, h.state().work.doc.toolpaths[0].moves()), "still as it was");
    h.run();
    assert_eq!(h.state().machining.stale.behind, [0], "and marked out of date");
    assert!(h.state_mut().output_problem(None).is_some());
    // Asked again, the answer can be now.
    h.state_mut().material_accepted(&before);
    h.run();
    click(&mut h, "Recalculate Now");
    assert!(!h.state().machining.stale.all);
    assert!(!std::sync::Arc::ptr_eq(&moves, h.state().work.doc.toolpaths[0].moves()), "worked out");
    h.run();
    assert!(h.state().machining.stale.behind.is_empty());
    assert_eq!(h.state_mut().output_problem(None), None);
    // With no toolpaths there's nothing to ask.
    h.state_mut().work.doc.toolpaths.clear();
    let thicker = h.state().work.doc.job.thickness() + 0.1;
    h.state_mut().work.doc.job.set_thickness(thicker);
    h.state_mut().material_accepted(&before);
    assert!(!h.state().machining.stale.ask);
}

#[test]
fn a_copied_piece_joins_the_toolpaths_of_what_it_came_from() {
    let (mut h, outline, hole, beside) = cut_piece();
    let moves = h.state().work.doc.toolpaths[0].moves().clone();
    h.state_mut().work.selection.shapes = vec![outline, hole];
    h.state_mut().copy_selected();
    h.state_mut().paste();
    // Pasted in place, then moved aside by a known distance.
    h.state_mut().work.translate_selected(4.0, 0.0);
    h.run();
    let copies = h.state().work.selection.shapes.clone();
    assert_eq!(copies.len(), 2);
    let (hole_copy, outline_copy) = (copies[1], copies[0]);
    assert_eq!(h.state().work.doc.toolpaths[0].op.source, [hole, hole_copy]);
    assert_eq!(h.state().work.doc.toolpaths[1].op.source, [outline, outline_copy]);
    // Not worked out yet, as for any change: it says so and waits.
    assert!(std::sync::Arc::ptr_eq(&moves, h.state().work.doc.toolpaths[0].moves()));
    assert_eq!(h.state().machining.stale.behind, [0, 1]);
    h.state_mut().recalculate_all();
    h.run();
    assert!(h.state().machining.stale.behind.is_empty());
    assert_eq!(h.state().work.doc.toolpaths[0].op.paths.len(), 2);
    // A shape in no piece stays out of it, however it's copied.
    h.state_mut().work.selection.shapes = vec![beside];
    h.state_mut().start_op(crate::cam::toolpath::OpKind::Drill);
    h.state_mut().calculate_op();
    h.state_mut().machining.right = RightMode::List;
    h.state_mut().layout.view3d = false;
    h.state_mut().work.selection.shapes = vec![beside];
    h.state_mut().copy_selected();
    h.state_mut().paste();
    h.run();
    assert_eq!(h.state().work.doc.toolpaths[2].op.source, [beside]);
    // Undo takes the copy back out of the toolpath.
    h.state_mut().work.selection.shapes = vec![outline, hole];
    h.state_mut().copy_selected();
    h.state_mut().paste();
    h.state_mut().do_undo();
    h.run();
    assert_eq!(h.state().work.doc.toolpaths[0].op.source, [hole, hole_copy]);
}

#[test]
fn the_toolpaths_of_one_piece_can_be_recalculated_from_the_list() {
    let (mut h, _, hole, beside) = cut_piece();
    // Something else is out of date too, and stays so.
    h.state_mut().work.selection.shapes = vec![beside];
    h.state_mut().start_op(crate::cam::toolpath::OpKind::Drill);
    h.state_mut().calculate_op();
    h.state_mut().machining.right = RightMode::List;
    h.state_mut().layout.view3d = false;
    h.state_mut().layout.left_tab = crate::ui::app::LeftTab::Layers;
    h.state_mut().work.selection.shapes = vec![beside];
    h.state_mut().work.translate_selected(0.5, 0.0);
    h.state_mut().work.selection.shapes = vec![hole];
    h.state_mut().work.translate_selected(0.5, 0.0);
    h.run();
    assert_eq!(h.state().machining.stale.behind, [0, 1, 2]);
    click(&mut h, "Recalculate for Piece 1");
    assert_eq!(h.state().machining.stale.behind, [2]);
}

#[test]
fn changing_the_unit_leaves_toolpaths_with_their_shapes() {
    let mut h = harness();
    let app = h.state_mut();
    app.load_sample();
    // A shape that keeps what it was drawn as: its lines are worked out again in each unit.
    let circle = crate::project::Prim::Circle { c: [5.0, 5.0], r: 2.0 };
    let id = app.work.doc.add_vector(circle.paths(), circle);
    app.work.selection.shapes = vec![id];
    app.start_op(crate::cam::toolpath::OpKind::Profile);
    app.calculate_op();
    assert!(app.work.doc.follow_tasks().is_empty());
    for units in [Units::Mm, Units::Inches, Units::Mm] {
        app.work.doc.set_units(units);
        assert!(app.work.doc.follow_tasks().is_empty(), "nothing was changed by {units:?}");
    }
    // One that was behind still is.
    app.work.doc.vectors.iter_mut().find(|v| v.id() == id).unwrap().place(&|p| [p[0] + 10.0, p[1]]);
    assert_eq!(app.work.doc.follow_tasks().len(), 1);
    app.work.doc.set_units(Units::Inches);
    assert_eq!(app.work.doc.follow_tasks().len(), 1);
}

#[test]
fn a_tool_changed_in_a_form_can_go_to_every_toolpath_with_that_cutter() {
    let (mut h, _) = job_with_shape(Prim::Circle { c: [5.0, 5.0], r: 1.0 });
    // Two toolpaths with copies of the same cutter.
    for _ in 0..2 {
        h.state_mut().start_op(crate::cam::toolpath::OpKind::Drill);
        h.state_mut().calculate_op();
    }
    assert_eq!(h.state().work.doc.toolpaths.len(), 2);
    let slower = h.state().work.doc.toolpaths[0].op.tool.feed / 2.0;
    let edit = |h: &mut Harness<'static, App>| {
        h.state_mut().work.selection.toolpath = Some(0);
        h.state_mut().edit_toolpath();
        if let RightMode::Op { op, .. } = &mut h.state_mut().machining.right {
            op.tool.feed = slower;
        }
        h.state_mut().calculate_op();
        h.run();
    };
    // Asked first; this toolpath alone keeps the other as it was.
    edit(&mut h);
    assert_eq!(h.state().machining.tool_share.asking, Some(1));
    click(&mut h, "This toolpath only");
    let feeds = |h: &Harness<'static, App>| h.state().work.doc.toolpaths.iter().map(|t| t.op.tool.feed).collect::<Vec<_>>();
    assert_eq!(feeds(&h)[0], slower);
    assert_ne!(feeds(&h)[1], slower);
    // Back as the other one, then changed for all: both take it, the other worked out again.
    let other = h.state().work.doc.toolpaths[1].op.tool.feed;
    h.state_mut().work.selection.toolpath = Some(0);
    h.state_mut().edit_toolpath();
    if let RightMode::Op { op, .. } = &mut h.state_mut().machining.right {
        op.tool.feed = other;
    }
    h.state_mut().machining.tool_share.answered = true;
    h.state_mut().calculate_op();
    h.run();
    edit(&mut h);
    click(&mut h, "All 2 toolpaths");
    h.run();
    assert_eq!(feeds(&h), [slower, slower]);
    assert!(h.state().machining.tool_share.then.is_none());
    assert!(!h.state().work.doc.toolpaths[1].moves().is_empty(), "worked out again");
}
