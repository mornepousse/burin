//! Calculating away from the window: the bar, stopping, what a failure says.

use super::*;

#[test]
fn toolpaths_are_worked_out_away_from_the_window_with_the_same_result() {
    let (mut h, id) = profile_of_square();
    let cut = cut_right_edge(&h);
    h.state_mut().machining.background_recalc = true;
    for q in h.state_mut().work.doc.vectors[0].paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
        q[0] += 1.0;
    }
    h.step();
    assert!(h.state().machining.recalc.is_none(), "the shape's change starts nothing");
    h.get_by_label("Recalculate all toolpaths").click();
    h.step();
    // Away from the window: the frame the button is pressed in doesn't wait for the work. (How
    // soon it ends depends on the machine, so whether it's still going a frame later isn't asked.)
    assert!(h.state().machining.recalc.is_some() || h.state().work.notices.status.contains("Recalculated"), "the button starts it");
    wait_for_recalc(&mut h);
    assert!((cut_right_edge(&h) - cut - 1.0).abs() < 0.03);
    assert_eq!(h.state().work.doc.toolpaths[0].op.source, [id]);
    assert!(h.state().work.notices.status.contains("Recalculated 1 toolpath"), "{}", h.state().work.notices.status);
    // And the form's Calculate, ending in the preview when the person asked for it.
    h.state_mut().machining.auto_open_3d = true;
    h.state_mut().work.selection.toolpath = Some(0);
    h.state_mut().edit_toolpath();
    h.step();
    h.step();
    h.get_by_label("Calculate").click();
    h.step();
    wait_for_recalc(&mut h);
    assert_eq!(h.state().work.doc.toolpaths.len(), 1);
    assert!(matches!(h.state().machining.right, RightMode::Preview));
    assert!(h.state().layout.view3d);
}

#[test]
fn a_bar_shows_how_far_it_has_gone_and_nothing_else_can_be_touched() {
    let (mut h, _) = profile_of_square();
    let op = h.state().work.doc.toolpaths[0].op.clone();
    let x = square_left(&h);
    let send = hold_recalc(
        &mut h,
        Finish::All { unchanged: 0, no_shapes: 0, warn: false, queued: vec!["Contour 1".into(), "Poche 2".into(), "Trous".into()] },
    );
    h.step();
    h.step();
    h.get_by_label_contains("Toolpath 1 of 3: Contour 1");
    send.send(Message::Done(Box::new((0, op.clone(), Ok(Vec::new()))))).unwrap();
    send.send(Message::Starting("Poche 2".into())).unwrap();
    h.step();
    h.step();
    h.get_by_label_contains("Toolpath 2 of 3: Poche 2");
    // The drawing can't be moved meanwhile, with the mouse or the keys.
    let (from, to) = {
        let a = h.state();
        (a.drawing.view2d.camera.to_screen([4.0, 3.0]), a.drawing.view2d.camera.to_screen([7.0, 3.0]))
    };
    h.hover_at(from);
    h.step();
    h.drag_at(from);
    h.step();
    h.hover_at(to);
    h.step();
    h.drop_at(to);
    h.step();
    h.key_press(egui::Key::ArrowRight);
    h.step();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.step();
    assert_eq!(square_left(&h), x);
    // The end of the work takes the bar away and keeps what was done.
    drop(send);
    h.step();
    h.step();
    assert!(h.state().machining.recalc.is_none());
    assert!(h.state().work.doc.toolpaths[0].moves().is_empty(), "what came back is kept");
    assert!(h.state().work.notices.status.contains("Stopped"), "only one of three came back: {}", h.state().work.notices.status);
}

#[test]
fn stopping_keeps_the_old_moves_of_what_isnt_finished() {
    let (mut h, _) = profile_of_square();
    let before = h.state().work.doc.toolpaths[0].moves().clone();
    let send = hold_recalc(
        &mut h,
        Finish::All { unchanged: 0, no_shapes: 0, warn: true, queued: vec!["Contour 1".into(), "Poche 2".into(), "Trous".into()] },
    );
    h.step();
    h.step();
    h.get_by_label("Stop").click();
    h.step();
    h.step();
    assert!(h.state().machining.recalc.is_none());
    assert!(std::sync::Arc::ptr_eq(&before, h.state().work.doc.toolpaths[0].moves()));
    assert!(h.state().work.notices.status.contains("Stopped"), "{}", h.state().work.notices.status);
    assert!(send.send(crate::ui::toolpaths::recalc::Message::Starting(String::new())).is_err(), "the work is told to stop");
    // A box names the toolpaths left unrecalculated.
    let told = h.state().work.notices.message.clone().unwrap_or_default();
    assert!(told.contains("cancelled") && told.contains("Contour 1") && told.contains("Trous"), "{told}");
}

/// With no toolpaths, Recalculate says there is nothing to recalculate.
#[test]
fn recalculating_with_no_toolpaths_says_so() {
    let mut a = App::for_tests();
    a.recalculate_all();
    assert!(a.work.notices.message.as_deref().is_some_and(|m| m.contains("No toolpaths to recalculate")), "{:?}", a.work.notices.message);
}

#[test]
fn stopping_a_calculation_leaves_the_toolpath_and_its_form() {
    let (mut h, _) = profile_of_square();
    let before = h.state().work.doc.toolpaths[0].moves().clone();
    h.state_mut().work.selection.toolpath = Some(0);
    h.state_mut().edit_toolpath();
    let RightMode::Op { op, .. } = h.state().machining.right.clone() else { panic!() };
    let _send = hold_recalc(&mut h, Finish::Calculate { form: op, editing: Some(0), tab: 0 });
    h.step();
    h.step();
    h.get_by_label("Stop").click();
    h.step();
    h.step();
    assert!(matches!(h.state().machining.right, RightMode::Op { .. }), "still in the form");
    assert!(std::sync::Arc::ptr_eq(&before, h.state().work.doc.toolpaths[0].moves()));
}

#[test]
fn a_failed_calculation_in_the_background_says_why_in_the_form() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().work.selection.shapes.clear();
    h.get_all_by_label("Toolpaths").last().unwrap().click();
    h.run();
    click(&mut h, "Profile toolpath");
    h.state_mut().machining.background_recalc = true;
    h.get_by_label("Calculate").click();
    h.step();
    h.step();
    wait_for_recalc(&mut h);
    assert!(matches!(&h.state().machining.right, RightMode::Op { error: Some(_), .. }));
}

/// On one thread, as in the web version, Calculate first puts its progress bar on the screen and
/// only works out the toolpath on a later frame, so the page shows something instead of freezing.
#[test]
fn on_one_thread_the_bar_shows_before_the_work() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().machining.one_thread = true;
    h.state_mut().machining.background_recalc = true;
    h.state_mut().start_op(crate::cam::toolpath::OpKind::Pocket);
    h.run();
    h.state_mut().calculate_from_form();
    h.step();
    h.step();
    assert!(h.state().machining.recalc.is_some(), "still to do");
    assert!(h.state().work.doc.toolpaths.is_empty(), "nothing worked out before the bar was seen");
    h.get_by_label("Calculating toolpaths");
    for _ in 0..6 {
        h.run();
    }
    assert!(h.state().machining.recalc.is_none());
    assert_eq!(h.state().work.doc.toolpaths.len(), 1);
}

/// With the web version's own settings, Recalculate does one toolpath at a frame with its bar up,
/// and going to the end of the carving goes a little at each frame: nothing holds the page until
/// all of it is done.
#[test]
fn in_a_browser_the_work_is_done_a_piece_at_each_frame() {
    let mut h = harness();
    crate::ui::in_a_browser::as_in_a_browser(h.state_mut());
    h.state_mut().load_sample();
    // The 3D picture comes a slice at each frame: about a hundred frames.
    h.run_steps(150);
    let total = h.state().work.doc.toolpaths.len();
    assert!(total > 1, "the sample has several toolpaths");
    h.state_mut().recalculate_all();
    h.step();
    assert!(h.state().machining.recalc.is_some(), "not all worked out in the frame it was asked in");
    let mut frames = 0;
    while h.state().machining.recalc.is_some() && frames < 50 {
        h.step();
        frames += 1;
    }
    assert!(h.state().machining.recalc.is_none(), "done after {frames} frames");
    assert!(frames >= total - 1, "one toolpath a frame: {frames} frames for {total}");

    let all: Vec<usize> = (0..total).collect();
    h.state_mut().preview(all);
    h.state_mut().rush_preview();
    h.step();
    assert!(h.state().model3d.view.carve.anim.playing, "the carving goes on over the next frames");
}
