//! The contour toolpath: passes, tabs, leads, where it starts.

use super::*;

#[test]
fn passes_set_in_their_window_are_the_passes_cut() {
    let mut h = job_with_square([5.0, 5.0]);
    let thick = h.state().work.doc.job.thickness();
    profile_on(&mut h, thick);
    click(&mut h, "Change passes...");
    assert!(h.state().machining.tp_list.passes_dialog.is_some());
    // Cancel changes nothing.
    h.state_mut().machining.tp_list.passes_dialog.as_mut().unwrap().count = 5;
    h.run();
    click(&mut h, "Use Number");
    h.get_all_by_label("Cancel").last().unwrap().click();
    h.run();
    let RightMode::Op { op, .. } = &h.state().machining.right else { panic!() };
    assert!(op.passes.is_empty());
    // OK keeps them, with one taken out.
    click(&mut h, "Change passes...");
    h.state_mut().machining.tp_list.passes_dialog.as_mut().unwrap().count = 5;
    h.run();
    click(&mut h, "Use Number");
    assert_eq!(h.state().machining.tp_list.passes_dialog.as_ref().unwrap().list.len(), 5);
    h.get_all_by_label("Delete").last().unwrap().click();
    h.run();
    assert_eq!(h.state().machining.tp_list.passes_dialog.as_ref().unwrap().list.len(), 4);
    h.get_all_by_label("OK").last().unwrap().click();
    h.run();
    assert!(h.state().machining.tp_list.passes_dialog.is_none());
    let RightMode::Op { op, .. } = &h.state().machining.right else { panic!() };
    assert_eq!(op.passes.len(), 4);
    assert!((op.passes[0] - thick * 2.0 / 5.0).abs() < 1e-9, "the first was taken out: {:?}", op.passes);
    click(&mut h, "Calculate");
    let moves = h.state().work.doc.toolpaths[0].moves().clone();
    let levels: std::collections::BTreeSet<i64> = moves.iter().filter(|m| !m.rapid).map(|m| (m.p[2] * 1e6).round() as i64).collect();
    assert_eq!(levels.len(), 4, "{levels:?}");
}

#[test]
fn the_last_pass_cannot_be_removed_and_clearing_leaves_one() {
    let mut h = job_with_square([5.0, 5.0]);
    let thick = h.state().work.doc.job.thickness();
    profile_on(&mut h, thick);
    click(&mut h, "Change passes...");
    click(&mut h, "Clear All Passes");
    assert_eq!(h.state().machining.tp_list.passes_dialog.as_ref().unwrap().list, [thick]);
    h.get_all_by_label("Delete").last().unwrap().click();
    h.run();
    assert_eq!(h.state().machining.tp_list.passes_dialog.as_ref().unwrap().list, [thick], "the full depth stays");
}

/// The pointer over the form, just above its Calculate button, and the wheel turned down, as by hand.
fn scroll_down_form(h: &mut Harness<'static, App>) {
    let over = h.get_by_label("Calculate").rect().center() - egui::vec2(0.0, 120.0);
    h.hover_at(over);
    for _ in 0..6 {
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -120.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Default::default(),
        });
        // The scroll glides for a few frames.
        h.run_steps(8);
    }
}

#[test]
fn every_tab_of_the_profile_form_changes_the_cut() {
    let mut h = job_with_square([5.0, 5.0]);
    h.get_all_by_label("Toolpaths").last().unwrap().click();
    h.run();
    click(&mut h, "Profile toolpath");
    h.state_mut().machining.show_advanced = true;
    h.run();
    click(&mut h, "Ramp down instead of plunging");
    click(&mut h, "Zig Zag");
    click(&mut h, "Leads");
    click(&mut h, "Come in from the side");
    click(&mut h, "Circular");
    // The drawing of the lead makes the form taller: scrolled down to reach what's under it.
    scroll_down_form(&mut h);
    click(&mut h, "Leave the same way");
    click(&mut h, "Order");
    click(&mut h, "Shortest Path");
    click(&mut h, "Start point");
    click(&mut h, "Near a point");
    click(&mut h, "Start point 5");
    // The form is taller than the window with every part open: scrolled down, as by hand.
    scroll_down_form(&mut h);
    click(&mut h, "Corners");
    click(&mut h, "Sharp external corners");
    let RightMode::Op { op, .. } = &h.state().machining.right else { panic!() };
    assert_eq!(op.ramp_kind, RampKind::ZigZag);
    assert!(op.ramp && op.lead && op.lead_circular && op.lead_out && op.sharp_corners);
    assert!(op.order_choices.unwrap().shortest);
    assert_eq!(op.start_at, StartAt::Near(4));
    click(&mut h, "Calculate");
    assert_eq!(h.state().work.doc.toolpaths.len(), 1);
    assert!(!h.state().work.doc.toolpaths[0].moves().is_empty());
}

#[test]
fn changing_where_a_toolpath_starts_moves_its_first_cut() {
    let first = |moves: &[Move]| moves.windows(2).find(|w| w[0].rapid && !w[1].rapid).map(|w| w[1].p).unwrap();
    let mut h = job_with_square([5.0, 5.0]);
    h.get_all_by_label("Toolpaths").last().unwrap().click();
    h.run();
    click(&mut h, "Profile toolpath");
    h.state_mut().machining.show_advanced = true;
    h.run();
    click(&mut h, "Start point");
    click(&mut h, "Near a point");
    // The picture of the start point pushes the spots below the fold.
    scroll_down_form(&mut h);
    click(&mut h, "Start point 1");
    click(&mut h, "Calculate");
    h.run();
    let top_left = first(h.state().work.doc.toolpaths[0].moves());
    // Opened again and changed, the same toolpath starts somewhere else.
    h.state_mut().work.selection.toolpath = Some(0);
    h.state_mut().edit_toolpath();
    h.run();
    click(&mut h, "Start point");
    scroll_down_form(&mut h);
    click(&mut h, "Start point 5");
    click(&mut h, "Calculate");
    h.run();
    assert_eq!(h.state().work.doc.toolpaths.len(), 1);
    let bottom_right = first(h.state().work.doc.toolpaths[0].moves());
    assert!(bottom_right[0] > top_left[0] + 0.5 && bottom_right[1] < top_left[1] - 0.5, "{top_left:?} then {bottom_right:?}");
}

#[test]
fn a_tab_is_as_long_in_the_carve_as_was_asked() {
    let mut app = App::for_tests();
    crate::ui::states::tab_demo(&mut app, 6.0);
    let (long, count) = tabs_in_the_carve(&app);
    println!("with the fix: {count} tabs, each {long:.2} mm");
    assert_eq!(count, 4);
    assert!((long - 6.0).abs() < 0.6, "{long}");
    // The tool stopping only the tab's length apart, as it did before.
    let mut before = App::for_tests();
    crate::ui::states::tab_demo(&mut before, 0.001);
    let (long, count) = tabs_in_the_carve(&before);
    println!("before the fix: {count} tabs, each {long:.2} mm");
    assert!(long < 0.6, "{long}");
}

/// Tabs put by hand: "Placed by hand" starts from where Burin spread them and lets clicks on
/// the drawing place them; a click on the shape puts one there, a click on a tab takes it off, and a tab dragged
/// slides along the shape.
#[test]
fn tabs_are_put_on_taken_off_and_slid_by_hand() {
    let (mut h, _) = profile_of_square();
    h.state_mut().machining.show_advanced = true;
    h.state_mut().edit_toolpath();
    h.run();
    if let RightMode::Op { op, .. } = &mut h.state_mut().machining.right {
        op.tabs = true;
        op.tab_count = 2;
    }
    h.run();
    click(&mut h, "Placed by hand");
    assert!(h.state().machining.tp_list.placing_tabs, "clicks on the drawing place tabs straight away");
    let spots = |h: &Harness<'static, App>| match &h.state().machining.right {
        RightMode::Op { op, .. } => (op.tab_spots.clone(), op.paths.clone()),
        _ => panic!("the form is open"),
    };
    let (start, paths) = spots(&h);
    assert_eq!(start.len(), 2, "two tabs spread evenly to start from");
    // A place on the shape away from both tabs: a corner.
    let corner = paths[0].pts[0];
    let at = h.state().drawing.view2d.camera.to_screen(corner);
    click_at(&mut h, at);
    let (now, _) = spots(&h);
    assert_eq!(now.len(), 3, "a tab put at the corner");
    assert!((now[2][0] - corner[0]).hypot(now[2][1] - corner[1]) < 0.05);
    // A click on it takes it off again.
    click_at(&mut h, at);
    assert_eq!(spots(&h).0.len(), 2);
    // Dragged, the first tab slides to the place on the shape nearest the pointer.
    let from = h.state().drawing.view2d.camera.to_screen(start[0]);
    let target = paths[0].pts[1];
    let to = h.state().drawing.view2d.camera.to_screen([target[0] + 0.3, target[1] + 0.3]);
    drag(&mut h, from, to);
    let (moved, _) = spots(&h);
    assert!((moved[0][0] - target[0]).hypot(moved[0][1] - target[1]) < 0.35, "{:?} against {target:?}", moved[0]);
    assert!(crate::cam::toolpath::nearest_on_paths(&paths, moved[0]).unwrap().1 < 1e-6, "still on the shape");
}

/// Tabs put on a shape go with it when it is moved and the toolpath recalculated.
#[test]
fn tabs_put_on_a_shape_follow_it_when_it_moves() {
    let (mut h, _) = profile_of_square();
    let edge = h.state().work.doc.toolpaths[0].op.paths[0].pts.clone();
    let mid = [(edge[0][0] + edge[1][0]) / 2.0, (edge[0][1] + edge[1][1]) / 2.0];
    {
        let a = h.state_mut();
        a.work.doc.toolpaths[0].op.tabs = true;
        a.work.doc.toolpaths[0].op.tab_spots = vec![mid];
        for q in a.work.doc.vectors[0].paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
            q[0] += 1.0;
            q[1] += 2.0;
        }
    }
    h.run();
    h.get_by_label("Recalculate all toolpaths").click();
    h.run();
    for _ in 0..200 {
        if h.state().machining.recalc.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        h.run();
    }
    let spots = &h.state().work.doc.toolpaths[0].op.tab_spots;
    assert_eq!(spots.len(), 1);
    assert!((spots[0][0] - mid[0] - 1.0).abs() < 1e-9 && (spots[0][1] - mid[1] - 2.0).abs() < 1e-9, "{spots:?} from {mid:?}");
}
