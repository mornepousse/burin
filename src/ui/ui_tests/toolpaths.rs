//! Toolpaths: their forms, calculating them, the moves and the machine files they make.

use super::*;

#[test]
fn every_toolpath_form_opens_and_explains_what_it_needs() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().right_open = true;
    h.run();
    for label in [
        "Profile toolpath",
        "Pocket toolpath",
        "Drill toolpath",
        "Quick engrave toolpath",
        "V-Carve toolpath",
        "Prism carve toolpath",
        "Moulding toolpath",
        "3D roughing toolpath",
        "3D finishing toolpath",
    ] {
        click(&mut h, label);
        assert!(matches!(h.state().right, RightMode::Op { .. }), "{label}");
        click(&mut h, "Calculate");
        assert!(matches!(&h.state().right, RightMode::Op { error: Some(_), .. }), "{label} needs something first");
        // Close appears once the left form is shut.
        h.get_all_by_label("Close").last().unwrap().click();
        h.run();
        assert!(matches!(h.state().right, RightMode::List), "{label}");
    }
}

#[test]
fn texture_needs_no_selection_and_save_form_lists_it() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().right_open = true;
    h.run();
    click(&mut h, "Texture toolpath");
    click(&mut h, "Calculate");
    assert_eq!(h.state().doc.toolpaths.len(), 1);
    assert_eq!(h.state().doc.toolpaths[0].op.name, "Texture 1");
    h.state_mut().right = RightMode::Save;
    h.run();
    h.get_by_label("Save the file...");
    assert!(h.state().gcode_text(None).unwrap().contains("Toolpath: Texture 1"));
}

#[test]
fn all_holes_of_one_size_can_be_resized_from_the_form() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    for x in [2.0, 4.0, 6.0] {
        let (c, r) = ([x, 3.0], 0.08);
        h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle(c, r))], Prim::Circle { c, r });
    }
    let (c, r) = ([5.0, 7.0], 1.0);
    h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle(c, r))], Prim::Circle { c, r });
    h.run();
    click(&mut h, "Modify several shapes");
    click(&mut h, "3 x  Circle, diameter 0.16 inches");
    assert_eq!(h.state().selected.len(), 3);
    match &mut h.state_mut().left {
        LeftForm::Xform(f) => {
            assert!((f.bulk_d - 0.16).abs() < 1e-3, "starts from their size");
            f.bulk_d = 0.25;
        }
        other => panic!("{other:?}"),
    }
    h.run();
    click(&mut h, "Apply to All Selected");
    let radii: Vec<f64> = h.state().doc.vectors.iter().map(|v| crate::geom::as_circle(&v.paths[0]).unwrap().1).collect();
    assert!((radii[0] - 0.125).abs() < 1e-3 && (radii[2] - 0.125).abs() < 1e-3, "{radii:?}");
    assert!((radii[3] - 1.0).abs() < 1e-3, "the big circle is left alone");
}

#[test]
fn a_flute_and_a_chamfer_calculate_from_the_toolpath_panel() {
    use crate::cam::toolpath::OpKind;
    for kind in [OpKind::Flute, OpKind::Chamfer] {
        let mut h = harness();
        click(&mut h, "Start a new project");
        click(&mut h, "OK");
        let line = crate::geom::Path::open(vec![[2.0, 2.0], [8.0, 8.0]]);
        let id = h.state_mut().doc.add_vector(vec![line], Prim::Free);
        h.state_mut().selected = vec![id];
        h.state_mut().start_op(kind);
        h.run();
        click(&mut h, "Calculate");
        assert_eq!(h.state().doc.toolpaths.len(), 1, "{kind:?}");
        assert!(!h.state().doc.toolpaths[0].moves.is_empty());
    }
}

#[test]
fn toolpaths_wait_for_recalculate_when_a_shape_is_edited_this_way() {
    let (mut h, id) = job_with_shape(Prim::Circle { c: [5.0, 5.0], r: 1.0 });
    h.state_mut().start_op(crate::cam::toolpath::OpKind::Drill);
    h.state_mut().calculate_op();
    h.state_mut().right = RightMode::List;
    h.state_mut().selected = vec![id];
    h.run();
    click(&mut h, "Draw circle");
    if let LeftForm::Draw(f) = &mut h.state_mut().left {
        f.c = [7.0, 7.0];
    }
    h.run();
    click(&mut h, "Apply");
    let drilled = |h: &Harness<'static, App>| {
        h.state().doc.toolpaths[0].moves.iter().any(|m| !m.rapid && (m.p[0] - 7.0).abs() < 1e-6 && (m.p[1] - 7.0).abs() < 1e-6)
    };
    assert!(!drilled(&h), "nothing is worked out on its own");
    assert_eq!(h.state().stale.behind, [0], "it's noted as out of date");
    h.state_mut().recalculate_all();
    h.run();
    assert!(drilled(&h), "the drill moved with the circle");
    assert!(h.state().stale.behind.is_empty());
}

#[test]
fn a_zero_away_from_the_corners_is_kept_exactly() {
    use crate::model3d::crv3d::tests::{material, sample, sample_compound};
    let dir = std::env::temp_dir().join(format!("burin-crv3d-off-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (name, min, max, datum, origin, bed) in [
        ("centre.crv3d", [-500.0, -500.0, -3.0], [500.0, 500.0, 0.0], 4, [500.0, 500.0], false),
        ("right.crv3d", [-1000.0, -415.0, -5.0], [0.0, 0.0, 0.0], 2, [1000.0, 415.0], false),
        ("bed.crv3d", [0.0, 0.0, 0.0], [400.0, 100.0, 12.0], 0, [0.0, 0.0], true),
        // Said to be at the bottom left, but with the zero 20 in from it.
        ("off.crv3d", [-20.0, -30.0, -3.0], [380.0, 170.0, 0.0], 0, [20.0, 30.0], false),
    ] {
        let file = dir.join(name);
        std::fs::write(&file, sample_compound(&material(min, max, datum), &sample())).unwrap();
        let mut a = App::default();
        a.open_path(file).unwrap();
        assert_eq!(a.doc.job.origin(), origin, "{name}");
        assert_eq!(a.doc.job.z_on_bed, bed, "{name}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_change_of_units_carries_the_kept_moves_along() {
    let mut a = opened_with_toolpath("tp-units");
    a.doc.set_units(crate::ui::app::Units::Inches);
    let t = &a.doc.toolpaths[0];
    assert!((t.moves[1].p[0] - 10.0 / 25.4).abs() < 1e-9);
    assert_eq!(t.kept_moves.as_ref().unwrap()[1], t.moves[1]);
    assert!(matches!(t.kept_steps.as_ref().unwrap()[1], crate::arcs::Step::Straight(m) if (m.p[0] - 10.0 / 25.4).abs() < 1e-9));
}

#[test]
fn a_cut_through_the_material_asks_first() {
    let mut h = job_with_square([5.0, 5.0]);
    let thick = h.state().doc.job.thickness;
    profile_on(&mut h, thick + 0.1);
    click(&mut h, "Calculate");
    assert!(h.state().tp_list.through_warning.is_some());
    assert!(h.state().doc.toolpaths.is_empty(), "nothing calculated yet");
    h.get_by_label_contains("Material thickness");
    click(&mut h, "Cancel");
    assert!(h.state().tp_list.through_warning.is_none());
    assert!(h.state().doc.toolpaths.is_empty(), "cancelled");
    assert!(matches!(h.state().right, RightMode::Op { .. }), "back to the form to change the depth");
    click(&mut h, "Calculate");
    click(&mut h, "Calculate Anyway");
    assert_eq!(h.state().doc.toolpaths.len(), 1);
}

#[test]
fn a_cut_to_exactly_the_thickness_does_not_ask() {
    let mut h = job_with_square([5.0, 5.0]);
    let thick = h.state().doc.job.thickness;
    profile_on(&mut h, thick);
    click(&mut h, "Calculate");
    assert!(h.state().tp_list.through_warning.is_none());
    assert_eq!(h.state().doc.toolpaths.len(), 1);
}

#[test]
fn the_preview_warns_of_toolpaths_now_deeper_than_the_material() {
    let mut h = job_with_square([5.0, 5.0]);
    let thick = h.state().doc.job.thickness;
    profile_on(&mut h, thick);
    click(&mut h, "Calculate");
    assert!(h.state().message.is_none());
    h.state_mut().preview(vec![0]);
    assert!(h.state().message.is_none(), "still fits");
    h.state_mut().doc.job.thickness = thick / 2.0;
    h.state_mut().preview(vec![0]);
    let name = h.state().doc.toolpaths[0].op.name.clone();
    let told = h.state().message.clone().expect("a warning");
    assert!(told.contains("cut through") && told.contains(&name), "{told}");
}

#[test]
fn passes_set_in_their_window_are_the_passes_cut() {
    let mut h = job_with_square([5.0, 5.0]);
    let thick = h.state().doc.job.thickness;
    profile_on(&mut h, thick);
    click(&mut h, "Change passes...");
    assert!(h.state().tp_list.passes_dialog.is_some());
    // Cancel changes nothing.
    h.state_mut().tp_list.passes_dialog.as_mut().unwrap().count = 5;
    h.run();
    click(&mut h, "Use Number");
    h.get_all_by_label("Cancel").last().unwrap().click();
    h.run();
    let RightMode::Op { op, .. } = &h.state().right else { panic!() };
    assert!(op.passes.is_empty());
    // OK keeps them, with one taken out.
    click(&mut h, "Change passes...");
    h.state_mut().tp_list.passes_dialog.as_mut().unwrap().count = 5;
    h.run();
    click(&mut h, "Use Number");
    assert_eq!(h.state().tp_list.passes_dialog.as_ref().unwrap().list.len(), 5);
    h.get_all_by_label("Delete").last().unwrap().click();
    h.run();
    assert_eq!(h.state().tp_list.passes_dialog.as_ref().unwrap().list.len(), 4);
    h.get_all_by_label("OK").last().unwrap().click();
    h.run();
    assert!(h.state().tp_list.passes_dialog.is_none());
    let RightMode::Op { op, .. } = &h.state().right else { panic!() };
    assert_eq!(op.passes.len(), 4);
    assert!((op.passes[0] - thick * 2.0 / 5.0).abs() < 1e-9, "the first was taken out: {:?}", op.passes);
    click(&mut h, "Calculate");
    let moves = h.state().doc.toolpaths[0].moves.clone();
    let levels: std::collections::BTreeSet<i64> = moves.iter().filter(|m| !m.rapid).map(|m| (m.p[2] * 1e6).round() as i64).collect();
    assert_eq!(levels.len(), 4, "{levels:?}");
}

#[test]
fn the_last_pass_cannot_be_removed_and_clearing_leaves_one() {
    let mut h = job_with_square([5.0, 5.0]);
    let thick = h.state().doc.job.thickness;
    profile_on(&mut h, thick);
    click(&mut h, "Change passes...");
    click(&mut h, "Clear All Passes");
    assert_eq!(h.state().tp_list.passes_dialog.as_ref().unwrap().list, [thick]);
    h.get_all_by_label("Delete").last().unwrap().click();
    h.run();
    assert_eq!(h.state().tp_list.passes_dialog.as_ref().unwrap().list, [thick], "the full depth stays");
}

#[test]
fn the_selector_chooses_by_kind_and_keeps_following_the_drawing() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let hole = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle([2.0, 2.0], 0.2))], Prim::Free);
    let plate = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([5.0, 5.0], 2.0, 2.0, 0.0))], Prim::Free);
    h.run();
    h.get_all_by_label("Toolpaths").last().unwrap().click();
    h.run();
    click(&mut h, "Profile toolpath");
    click(&mut h, "Pick by kind...");
    click(&mut h, "Closed Vectors ...");
    assert_eq!(h.state().selected, [hole, plate]);
    click(&mut h, "Only Circles");
    assert_eq!(h.state().selected, [hole], "follows the filters at once");
    click(&mut h, "Associate with toolpath");
    h.get_all_by_label("Close").last().unwrap().click();
    h.run();
    assert!(h.state().tp_list.selector_dialog.is_none());
    // A circle drawn afterwards is picked up by the next calculation.
    let later = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle([7.0, 2.0], 0.2))], Prim::Free);
    h.run();
    click(&mut h, "Calculate");
    assert_eq!(h.state().doc.toolpaths[0].op.source, [hole, later]);
}

#[test]
fn every_tab_of_the_profile_form_changes_the_cut() {
    use crate::cam::toolpath::{RampKind, StartAt};
    let mut h = job_with_square([5.0, 5.0]);
    h.get_all_by_label("Toolpaths").last().unwrap().click();
    h.run();
    click(&mut h, "Profile toolpath");
    h.state_mut().show_advanced = true;
    h.run();
    click(&mut h, "Ramp down instead of plunging");
    click(&mut h, "Zig Zag");
    click(&mut h, "Leads");
    click(&mut h, "Come in from the side");
    click(&mut h, "Circular");
    click(&mut h, "Leave the same way");
    click(&mut h, "Order");
    click(&mut h, "Shortest Path");
    click(&mut h, "Start point");
    click(&mut h, "Near a point");
    click(&mut h, "Start point 5");
    // The form is taller than the window with every part open: scrolled down, as by hand.
    let over = h.get_by_label("Start point").rect().center();
    h.hover_at(over);
    for _ in 0..6 {
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -120.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Default::default(),
        });
        h.run();
    }
    click(&mut h, "Corners");
    click(&mut h, "Sharp external corners");
    let RightMode::Op { op, .. } = &h.state().right else { panic!() };
    assert_eq!(op.ramp_kind, RampKind::ZigZag);
    assert!(op.ramp && op.lead && op.lead_circular && op.lead_out && op.sharp_corners);
    assert!(op.order_choices.unwrap().shortest);
    assert_eq!(op.start_at, StartAt::Near(4));
    click(&mut h, "Calculate");
    assert_eq!(h.state().doc.toolpaths.len(), 1);
    assert!(!h.state().doc.toolpaths[0].moves.is_empty());
}

#[test]
fn a_toolpath_stays_as_it_is_when_its_shape_is_dragged_until_recalculate() {
    let mut h = square_with_profile();
    let before = cut_right_edge(&h);
    let id = h.state().doc.vectors[0].id;
    h.state_mut().selected = vec![id];
    h.state_mut().handles_on = Some(vec![id]);
    h.run();
    let (from, to) = {
        let a = h.state();
        (a.to_screen([4.0, 3.0]), a.to_screen([6.0, 3.0]))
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
    assert_eq!(h.state().stale.behind, [0]);
    assert!(h.state().status.contains("no longer match"), "{}", h.state().status);
    click(&mut h, "Recalculate all toolpaths");
    assert!((cut_right_edge(&h) - before - 2.0).abs() < 0.03, "{before} then {}", cut_right_edge(&h));
    assert!(h.state().status.contains("Recalculated 1"), "{}", h.state().status);
    assert!(h.state().stale.behind.is_empty());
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
    for q in h.state_mut().doc.vectors[0].paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
        q[0] += 1.0;
    }
    h.run();
    assert_eq!(cut_right_edge(&h), before);
    assert_eq!(h.state().stale.behind, [0]);
    click(&mut h, "Recalculate all toolpaths");
    assert!((cut_right_edge(&h) - before - 1.0).abs() < 0.03);
}

#[test]
fn recalculating_says_what_it_did_and_clears_the_old_carving() {
    let mut h = square_with_profile();
    h.state_mut().preview(vec![0]);
    h.state_mut().carve.anim.playing = false;
    assert!(h.state().carve.sim.is_some());
    h.run();
    click(&mut h, "Recalculate all toolpaths");
    assert!(h.state().status.contains("Recalculated 1"), "{}", h.state().status);
    assert!(h.state().carve.sim.is_none(), "the carving came from the old moves");
}

#[test]
fn a_carving_stays_until_its_toolpaths_are_recalculated() {
    let mut h = square_with_profile();
    h.state_mut().preview(vec![0]);
    h.state_mut().carve.anim.playing = false;
    h.run();
    assert!(h.state().carve.sim.is_some());
    for q in h.state_mut().doc.vectors[0].paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
        q[1] += 1.0;
    }
    h.run();
    assert!(h.state().carve.sim.is_some(), "its toolpath hasn't changed");
    h.state_mut().recalculate_all();
    h.run();
    assert!(h.state().carve.sim.is_none());
}

#[test]
fn an_unrelated_shape_leaves_the_toolpath_and_its_carving_alone() {
    let mut h = square_with_profile();
    h.state_mut().preview(vec![0]);
    h.state_mut().carve.anim.playing = false;
    h.run();
    let moves = h.state().doc.toolpaths[0].moves.clone();
    h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle([8.0, 8.0], 0.5))], Prim::Free);
    h.run();
    assert!(std::sync::Arc::ptr_eq(&moves, &h.state().doc.toolpaths[0].moves));
    assert!(h.state().carve.sim.is_some());
}

#[test]
fn a_toolpath_that_cannot_follow_says_so_when_recalculated() {
    let mut a = opened_with_toolpath("tp-cannot");
    a.doc.toolpaths[0].op.source.clear();
    let saved = a.doc.toolpaths[0].moves.clone();
    for q in a.doc.vectors.iter_mut().flat_map(|v| v.paths.iter_mut()).flat_map(|p| p.pts.iter_mut()) {
        q[0] += 5.0;
    }
    a.recalculate_all();
    a.recalculate_all();
    assert_eq!(saved, a.doc.toolpaths[0].moves, "kept, not silently emptied");
    assert!(a.status.contains("can't follow"), "{}", a.status);
}

#[test]
fn opening_a_toolpath_selects_its_shapes_again() {
    let (mut h, id) = profile_of_square();
    h.state_mut().selected.clear();
    h.run();
    h.state_mut().edit_toolpath();
    h.run();
    assert_eq!(h.state().selected, [id]);
    // Calculating straight away keeps it on the same shape.
    click(&mut h, "Calculate");
    assert_eq!(h.state().doc.toolpaths[0].op.source, [id]);
}

#[test]
fn opening_a_toolpath_forgets_other_shapes_that_were_selected() {
    let (mut h, id) = profile_of_square();
    let other = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle([8.0, 8.0], 0.5))], Prim::Free);
    h.state_mut().selected = vec![other];
    h.state_mut().edit_toolpath();
    assert_eq!(h.state().selected, [id], "not the circle that happened to be selected");
    // And another shape can still be chosen while in it.
    h.state_mut().selected = vec![other];
    h.run();
    click(&mut h, "Calculate");
    assert_eq!(h.state().doc.toolpaths[0].op.source, [other]);
}

#[test]
fn holding_an_arrow_is_one_undo_and_the_toolpath_stays() {
    use egui::{Event, Key, Modifiers};
    let (mut h, _) = profile_of_square();
    let (x, cut, steps) = (square_left(&h), cut_right_edge(&h), h.state().undo.len());
    let down = |repeat: bool| Event::Key { key: Key::ArrowRight, physical_key: None, pressed: true, repeat, modifiers: Modifiers::NONE };
    h.event(down(false));
    h.run();
    for _ in 0..4 {
        h.event(down(true));
        h.run();
    }
    assert!((square_left(&h) - x - 0.25).abs() < 1e-9, "five steps");
    assert_eq!(cut_right_edge(&h), cut, "not while the key is held");
    assert!(h.state().stale.behind.is_empty(), "nor is it even looked at yet");
    h.event(Event::Key { key: Key::ArrowRight, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE });
    h.run();
    assert_eq!(cut_right_edge(&h), cut, "nor on release");
    assert_eq!(h.state().stale.behind, [0]);
    assert_eq!(h.state().undo.len(), steps + 1);
    h.state_mut().do_undo();
    h.run();
    assert_eq!(square_left(&h), x);
    assert!((cut_right_edge(&h) - cut).abs() < 1e-9);
}

#[test]
fn the_zero_can_go_anywhere_and_comes_back() {
    let mut j = Job::default();
    for datum in [Datum::BottomLeft, Datum::TopRight, Datum::Centre, Datum::TopLeft, Datum::BottomRight] {
        j.datum = datum;
        j.set_origin([3.0, 7.0]);
        assert_eq!(j.origin(), [3.0, 7.0], "{datum:?}");
    }
}

#[test]
fn the_move_form_moves_the_zero_and_the_gcode_counts_from_it() {
    let mut h = job_with_square([5.0, 5.0]);
    // The zero on its own, as Edit > Move X/Y Zero opens it.
    h.state_mut().start_xform(Xform::Move);
    if let LeftForm::Xform(f) = &mut h.state_mut().left {
        f.zero_only = true;
    }
    h.run();
    click(&mut h, "Zero to Anchor");
    // Anchored at the middle of the square by default or its corner, it is where the anchor says.
    let (lo, hi) = h.state().selected_bbox().unwrap();
    let anchor = match &h.state().left {
        LeftForm::Xform(f) => f.anchor,
        _ => panic!(),
    };
    assert_eq!(h.state().doc.job.origin(), crate::ui::drawing::edit::anchor_point(lo, hi, anchor));
    assert!(!h.state().undo.is_empty());
    click(&mut h, "Back to Corner");
    assert_eq!(h.state().doc.job.origin(), [0.0, 0.0]);
    h.state_mut().doc.job.set_origin([2.0, 1.0]);
    h.state_mut().right = RightMode::List;
    h.state_mut().right_open = true;
    h.state_mut().close_left_form();
    h.run();
    // Seen in the toolpath panel, and one click from the settings.
    h.get_by_label_contains("X0 Y0: 2.0, 1.0");
    h.get_all_by_label("X/Y zero").last().unwrap().click();
    h.run();
    assert!(matches!(h.state().right, RightMode::Material(_)));
}

#[test]
fn the_list_shows_what_kind_each_toolpath_is() {
    let mut h = job_with_square([5.0, 5.0]);
    h.get_all_by_label("Toolpaths").last().unwrap().click();
    h.run();
    click(&mut h, "Profile toolpath");
    click(&mut h, "Calculate");
    h.state_mut().right = RightMode::Op {
        op: Box::new(crate::cam::toolpath::blank_op(
            crate::cam::toolpath::OpKind::Pocket,
            "P".into(),
            crate::cam::toolpath::default_tools()[0].clone(),
            0.1,
            Vec::new(),
        )),
        editing: None,
        tab: 0,
        error: None,
    };
    h.run();
    click(&mut h, "Calculate");
    h.state_mut().view3d = false;
    h.state_mut().right = RightMode::List;
    h.run();
    h.get_by_label("Profile cut");
    assert!(h.query_all_by_label("Pocket").count() >= 1);
}

#[test]
fn rates_can_be_shown_per_minute_or_per_second_and_stay_per_minute_inside() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().doc.set_units(Units::Mm);
    h.run();
    h.get_all_by_label("Toolpaths").last().unwrap().click();
    h.run();
    click(&mut h, "Profile toolpath");
    h.state_mut().tp_list.edit_passes = true;
    if let RightMode::Op { op, .. } = &mut h.state_mut().right {
        op.tool.feed = 3000.0;
    }
    h.run();
    assert!(h.get_all_by_label("mm/min").next().is_some());
    click(&mut h, "mm/s");
    let RightMode::Op { op, .. } = &h.state().right else { panic!() };
    assert!(op.tool.per_second);
    assert_eq!(op.tool.feed, 3000.0, "showing it another way doesn't change it");
    assert!(h.get_all_by_value("50.0").next().is_some(), "3000 mm/min is shown as 50 mm/s");
    // The G-code's feed is still per minute.
    click(&mut h, "Calculate");
    h.state_mut().posts.index = 1;
    let a = h.state();
    assert!(a.doc.toolpaths[0].op.tool.per_second);
    let text = a.gcode_text_named(Some(0), "x").unwrap_or_default();
    assert!(text.contains("F3000"), "{}", &text[..text.len().min(500)]);
}

#[test]
fn toolpaths_are_worked_out_away_from_the_window_with_the_same_result() {
    let (mut h, id) = profile_of_square();
    let cut = cut_right_edge(&h);
    h.state_mut().background_recalc = true;
    for q in h.state_mut().doc.vectors[0].paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
        q[0] += 1.0;
    }
    h.step();
    assert!(h.state().recalc.is_none(), "the shape's change starts nothing");
    h.get_by_label("Recalculate all toolpaths").click();
    h.step();
    // Away from the window: the frame the button is pressed in doesn't wait for the work. (How
    // soon it ends depends on the machine, so whether it's still going a frame later isn't asked.)
    assert!(h.state().recalc.is_some() || h.state().status.contains("Recalculated"), "the button starts it");
    wait_for_recalc(&mut h);
    assert!((cut_right_edge(&h) - cut - 1.0).abs() < 0.03);
    assert_eq!(h.state().doc.toolpaths[0].op.source, [id]);
    assert!(h.state().status.contains("Recalculated 1 toolpath"), "{}", h.state().status);
    // And the form's Calculate, ending in the preview as it should.
    h.state_mut().selected_tp = Some(0);
    h.state_mut().edit_toolpath();
    h.step();
    h.step();
    h.get_by_label("Calculate").click();
    h.step();
    wait_for_recalc(&mut h);
    assert_eq!(h.state().doc.toolpaths.len(), 1);
    assert!(matches!(h.state().right, RightMode::Preview));
    assert!(h.state().view3d);
}

#[test]
fn a_bar_shows_how_far_it_has_gone_and_nothing_else_can_be_touched() {
    use crate::ui::toolpaths::recalc::{Finish, Message};
    let (mut h, _) = profile_of_square();
    let op = h.state().doc.toolpaths[0].op.clone();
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
        (a.to_screen([4.0, 3.0]), a.to_screen([7.0, 3.0]))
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
    assert!(h.state().recalc.is_none());
    assert!(h.state().doc.toolpaths[0].moves.is_empty(), "what came back is kept");
    assert!(h.state().status.contains("Stopped"), "only one of three came back: {}", h.state().status);
}

#[test]
fn stopping_keeps_the_old_moves_of_what_isnt_finished() {
    use crate::ui::toolpaths::recalc::Finish;
    let (mut h, _) = profile_of_square();
    let before = h.state().doc.toolpaths[0].moves.clone();
    let send = hold_recalc(
        &mut h,
        Finish::All { unchanged: 0, no_shapes: 0, warn: true, queued: vec!["Contour 1".into(), "Poche 2".into(), "Trous".into()] },
    );
    h.step();
    h.step();
    h.get_by_label("Stop").click();
    h.step();
    h.step();
    assert!(h.state().recalc.is_none());
    assert!(std::sync::Arc::ptr_eq(&before, &h.state().doc.toolpaths[0].moves));
    assert!(h.state().status.contains("Stopped"), "{}", h.state().status);
    assert!(send.send(crate::ui::toolpaths::recalc::Message::Starting(String::new())).is_err(), "the work is told to stop");
    // A box names the toolpaths left unrecalculated.
    let told = h.state().message.clone().unwrap_or_default();
    assert!(told.contains("cancelled") && told.contains("Contour 1") && told.contains("Trous"), "{told}");
}

/// With no toolpaths, Recalculate says there is nothing to recalculate.
#[test]
fn recalculating_with_no_toolpaths_says_so() {
    let mut a = App::default();
    a.recalculate_all();
    assert!(a.message.as_deref().is_some_and(|m| m.contains("No toolpaths to recalculate")), "{:?}", a.message);
}

#[test]
fn stopping_a_calculation_leaves_the_toolpath_and_its_form() {
    use crate::ui::toolpaths::recalc::Finish;
    let (mut h, _) = profile_of_square();
    let before = h.state().doc.toolpaths[0].moves.clone();
    h.state_mut().selected_tp = Some(0);
    h.state_mut().edit_toolpath();
    let RightMode::Op { op, .. } = h.state().right.clone() else { panic!() };
    let _send = hold_recalc(&mut h, Finish::Calculate { form: op, editing: Some(0), tab: 0 });
    h.step();
    h.step();
    h.get_by_label("Stop").click();
    h.step();
    h.step();
    assert!(matches!(h.state().right, RightMode::Op { .. }), "still in the form");
    assert!(std::sync::Arc::ptr_eq(&before, &h.state().doc.toolpaths[0].moves));
}

#[test]
fn a_failed_calculation_in_the_background_says_why_in_the_form() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().selected.clear();
    h.get_all_by_label("Toolpaths").last().unwrap().click();
    h.run();
    click(&mut h, "Profile toolpath");
    h.state_mut().background_recalc = true;
    h.get_by_label("Calculate").click();
    h.step();
    h.step();
    wait_for_recalc(&mut h);
    assert!(matches!(&h.state().right, RightMode::Op { error: Some(_), .. }));
}

#[test]
fn recalculating_warns_of_every_toolpath_past_the_material() {
    let mut h = deep_profile();
    click(&mut h, "Recalculate all toolpaths");
    let told = h.state().message.clone().expect("a warning");
    assert!(told.contains("cut through") && told.contains("Profile 1") && told.contains("0.53") && told.contains("0.5 "), "{told}");
    assert!(told.contains("sacrificial"), "it may well be meant: {told}");
    // It only warns: the toolpath is still there, and is cleared with OK.
    assert_eq!(h.state().doc.toolpaths.len(), 1);
    h.get_all_by_label("OK").last().unwrap().click();
    h.run();
    assert!(h.state().message.is_none());
}

#[test]
fn recalculating_after_a_shape_changed_warns_too_but_not_within_the_material() {
    let mut h = deep_profile();
    for q in h.state_mut().doc.vectors[0].paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
        q[0] += 1.0;
    }
    h.run();
    h.state_mut().recalculate_all();
    h.run();
    assert!(h.state().message.as_deref().unwrap_or("").contains("Profile 1"), "{:?}", h.state().message);
    // Within the material nothing is said.
    let mut h = square_with_profile();
    click(&mut h, "Recalculate all toolpaths");
    assert!(h.state().message.is_none());
    for q in h.state_mut().doc.vectors[0].paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
        q[0] += 1.0;
    }
    h.run();
    assert!(h.state().message.is_none());
}

#[test]
fn only_the_toolpaths_that_went_too_deep_and_were_redone_are_named() {
    let mut h = deep_profile();
    h.state_mut().doc.toolpaths[0].op.name = "Traverse".into();
    // A second toolpath within the material, on another shape.
    let other = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle([8.0, 8.0], 0.5))], Prim::Free);
    h.state_mut().selected = vec![other];
    h.state_mut().start_op(crate::cam::toolpath::OpKind::Profile);
    h.state_mut().calculate_op();
    h.state_mut().doc.toolpaths[1].op.name = "Dedans".into();
    h.state_mut().view3d = false;
    h.state_mut().right = RightMode::List;
    h.run();
    click(&mut h, "Recalculate all toolpaths");
    let told = h.state().message.clone().unwrap();
    assert!(told.contains("Traverse") && !told.contains("Dedans"), "{told}");
    h.state_mut().message = None;
    // Moving the other shape redoes only that one: it stays within the material, so nothing is said.
    for q in h.state_mut().doc.vectors[1].paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
        q[0] -= 1.0;
    }
    h.run();
    assert!(h.state().message.is_none(), "{:?}", h.state().message);
}

#[test]
fn a_recalculation_in_the_background_warns_when_it_ends() {
    let mut h = deep_profile();
    h.state_mut().background_recalc = true;
    h.get_by_label("Recalculate all toolpaths").click();
    h.step();
    h.step();
    // On a quick computer it can be done already.
    assert!(h.state().recalc.is_none() || h.state().message.is_none(), "not before it's done");
    if h.state().recalc.is_some() {
        wait_for_recalc(&mut h);
    }
    assert!(h.state().message.as_deref().unwrap_or("").contains("Profile 1"));
}

#[test]
fn a_long_list_of_toolpaths_past_the_material_fits_the_warning() {
    let mut h = deep_profile();
    let one = h.state().doc.toolpaths[0].clone();
    for _ in 0..30 {
        h.state_mut().doc.toolpaths.push(one.clone());
    }
    h.state_mut().warn_if_too_deep(&(0..31).collect::<Vec<_>>());
    let told = h.state().message.clone().unwrap();
    assert!(told.contains("and 19 more"), "{told}");
    assert!(told.lines().count() < 25);
}

#[test]
fn a_project_opening_is_not_a_warning_yet() {
    let mut h = deep_profile();
    let dir = std::env::temp_dir().join(format!("burin-open-deep-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("job.burin");
    h.state_mut().doc.toolpaths[0].moves = Default::default();
    std::fs::write(&file, serde_json::to_string(&h.state().doc).unwrap()).unwrap();
    let mut a = App::default();
    a.open_path(file).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(a.message.is_none());
    assert!(!a.doc.toolpaths[0].moves.is_empty(), "its moves are worked out again all the same");
    // The preview still tells.
    a.preview(vec![0]);
    assert!(a.message.as_deref().unwrap_or("").contains("cut through"));
}

#[test]
fn a_toolpath_deeper_than_its_settings_say_warns_from_its_moves() {
    // Such as a V-carve, whose depth comes from the width of the shape.
    let mut h = square_with_profile();
    let thick = h.state().doc.job.thickness;
    h.state_mut().doc.toolpaths[0].op.kind = crate::cam::toolpath::OpKind::VCarve;
    h.state_mut().doc.toolpaths[0].op.flat_depth = 0.0;
    h.state_mut().doc.toolpaths[0].moves = std::sync::Arc::new(vec![
        crate::cam::toolpath::Move { p: [1.0, 1.0, 1.0], rapid: true, join: false },
        crate::cam::toolpath::Move { p: [1.0, 1.0, -thick - 0.2], rapid: false, join: false },
    ]);
    h.state_mut().warn_if_too_deep(&[0]);
    assert!(h.state().message.as_deref().unwrap_or("").contains("cut through"), "{:?}", h.state().message);
}

#[test]
fn a_v_carve_wider_than_the_material_is_deep_stays_within_it_and_warns_of_nothing() {
    // A V-carve goes as deep as the shape is wide, and no deeper than the bottom of the material:
    // 2 wide with this bit would go through it.
    let mut h = job_with_square([5.0, 5.0]);
    let thick = h.state().doc.job.thickness;
    h.state_mut().start_op(crate::cam::toolpath::OpKind::VCarve);
    let RightMode::Op { op, .. } = &h.state().right else { panic!() };
    assert!(crate::cam::toolpath::deepest_cut_in(op, thick) <= thick, "its settings see no danger");
    h.state_mut().confirm_depth_then_calculate();
    assert!(h.state().tp_list.through_warning.is_none());
    let tp = &h.state().doc.toolpaths[0];
    let deep = crate::cam::toolpath::deepest_move(&tp.moves);
    assert!((deep - thick).abs() < 1e-9, "down to the bottom of the material, {thick}, and no further: {deep}");
    assert!(crate::cam::toolpath::deepest_cut_in(&tp.op, thick) <= thick + 1e-9);
    assert!(!h.state().message.as_deref().unwrap_or("").contains("cut through"), "{:?}", h.state().message);
    // Looked over, it says the material held it back.
    let found = crate::ui::toolpaths::checks::check_toolpath(tp, &h.state().doc.job, &h.state().doc.machine_on_job());
    assert!(found.iter().any(|f| f.text.contains("not thick enough")), "{found:?}");
}

#[test]
fn a_saved_ramp_keeps_its_own_kind_and_limit_when_followed() {
    let mut a = opened_with_toolpath("tp-ramp");
    let saved = &mut a.doc.toolpaths[0].op;
    saved.ramp = true;
    saved.ramp_kind = crate::cam::toolpath::RampKind::ZigZag;
    saved.ramp_distance = 5.0;
    let id = a.doc.toolpaths[0].op.source[0];
    for q in a.doc.vectors.iter_mut().filter(|v| v.id == id).flat_map(|v| v.paths.iter_mut()).flat_map(|p| p.pts.iter_mut()) {
        q[0] += 5.0;
    }
    a.recalculate_all();
    assert_eq!(a.doc.toolpaths[0].op.ramp_kind, crate::cam::toolpath::RampKind::ZigZag);
}

#[test]
fn cutting_into_the_sacrificial_board_brings_no_warning() {
    let mut h = job_on_board(3.0, 13.8);
    click(&mut h, "Calculate");
    assert!(h.state().tp_list.through_warning.is_none());
    assert_eq!(h.state().doc.toolpaths.len(), 1, "calculated without asking");
    h.state_mut().view3d = false;
    h.state_mut().right = RightMode::List;
    h.run();
    click(&mut h, "Recalculate all toolpaths");
    assert!(h.state().message.is_none(), "{:?}", h.state().message);
    h.state_mut().preview(vec![0]);
    assert!(h.state().message.is_none(), "{:?}", h.state().message);
}

#[test]
fn right_down_to_the_bottom_of_the_board_is_still_fine() {
    let mut h = job_on_board(3.0, 16.0);
    click(&mut h, "Calculate");
    assert!(h.state().tp_list.through_warning.is_none());
    assert_eq!(h.state().doc.toolpaths.len(), 1);
}

#[test]
fn going_past_the_board_warns_at_every_step() {
    let mut h = job_on_board(3.0, 16.5);
    click(&mut h, "Calculate");
    assert_eq!(h.state().tp_list.through_warning, Some(16.5), "asks first");
    h.get_by_label_contains("Sacrificial board: 3.0 mm, 16.0 mm in all");
    click(&mut h, "Calculate Anyway");
    assert_eq!(h.state().doc.toolpaths.len(), 1);
    h.state_mut().view3d = false;
    h.state_mut().right = RightMode::List;
    h.run();
    click(&mut h, "Recalculate all toolpaths");
    let told = h.state().message.clone().expect("a warning");
    assert!(
        told.contains("through the sacrificial board")
            && told.contains("13.0 mm + board: 3.0 mm = 16.0 mm")
            && told.contains("0.5 mm past the sacrificial board"),
        "{told}"
    );
}

#[test]
fn with_no_board_the_warning_starts_at_the_material_and_says_where_to_enter_one() {
    let mut h = job_on_board(0.0, 13.8);
    click(&mut h, "Calculate");
    assert_eq!(h.state().tp_list.through_warning, Some(13.8));
    click(&mut h, "Calculate Anyway");
    h.state_mut().view3d = false;
    h.state_mut().right = RightMode::List;
    h.run();
    click(&mut h, "Recalculate all toolpaths");
    let told = h.state().message.clone().expect("a warning");
    assert!(told.contains("through the material") && told.contains("job's settings"), "{told}");
}

#[test]
fn the_board_is_set_in_the_job_and_material_forms_and_converts_with_units() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    h.get_by_label_contains("Cutting into it brings no warning");
    click(&mut h, "OK");
    h.state_mut().doc.job.spoil_board = 0.125;
    h.state_mut().doc.set_units(Units::Mm);
    assert!((h.state().doc.job.spoil_board - 3.175).abs() < 1e-9);
    h.state_mut().right_open = true;
    h.state_mut().right = RightMode::Material(Box::new(h.state().doc.clone()));
    h.run();
    h.get_by_label_contains("Cutting into it brings no warning");
    // A project saved before there was such a thing opens with none.
    let text = serde_json::to_string(&h.state().doc).unwrap().replace("\"spoil_board\":3.175,", "");
    assert!(!text.contains("spoil_board"));
    let old: crate::ui::app::Doc = serde_json::from_str(&text).unwrap();
    assert_eq!(old.job.spoil_board, 0.0);
}

#[test]
fn changing_where_a_toolpath_starts_moves_its_first_cut() {
    use crate::cam::toolpath::Move;
    let first = |moves: &[Move]| moves.windows(2).find(|w| w[0].rapid && !w[1].rapid).map(|w| w[1].p).unwrap();
    let mut h = job_with_square([5.0, 5.0]);
    h.get_all_by_label("Toolpaths").last().unwrap().click();
    h.run();
    click(&mut h, "Profile toolpath");
    h.state_mut().show_advanced = true;
    h.run();
    click(&mut h, "Start point");
    click(&mut h, "Near a point");
    click(&mut h, "Start point 1");
    click(&mut h, "Calculate");
    h.run();
    let top_left = first(&h.state().doc.toolpaths[0].moves);
    // Opened again and changed, the same toolpath starts somewhere else.
    h.state_mut().selected_tp = Some(0);
    h.state_mut().edit_toolpath();
    h.run();
    click(&mut h, "Start point");
    click(&mut h, "Start point 5");
    click(&mut h, "Calculate");
    h.run();
    assert_eq!(h.state().doc.toolpaths.len(), 1);
    let bottom_right = first(&h.state().doc.toolpaths[0].moves);
    assert!(bottom_right[0] > top_left[0] + 0.5 && bottom_right[1] < top_left[1] - 0.5, "{top_left:?} then {bottom_right:?}");
}

#[test]
fn a_tab_is_as_long_in_the_carve_as_was_asked() {
    let mut app = App::default();
    crate::ui::states::tab_demo(&mut app, 6.0);
    let (long, count) = tabs_in_the_carve(&app);
    println!("with the fix: {count} tabs, each {long:.2} mm");
    assert_eq!(count, 4);
    assert!((long - 6.0).abs() < 0.6, "{long}");
    // The tool stopping only the tab's length apart, as it did before.
    let mut before = App::default();
    crate::ui::states::tab_demo(&mut before, 0.001);
    let (long, count) = tabs_in_the_carve(&before);
    println!("before the fix: {count} tabs, each {long:.2} mm");
    assert!(long < 0.6, "{long}");
}

#[test]
fn changing_the_material_asks_before_recalculating() {
    let mut h = square_with_profile();
    let moves = h.state().doc.toolpaths[0].moves.clone();
    // Nothing changed: nothing is asked, and nothing is worked out.
    let before = h.state().doc.clone();
    h.state_mut().material_accepted(&before);
    h.run();
    assert!(!h.state().stale.ask);
    assert!(std::sync::Arc::ptr_eq(&moves, &h.state().doc.toolpaths[0].moves));
    // Thicker: it asks, and still hasn't worked anything out.
    h.state_mut().doc.job.thickness += 0.1;
    h.state_mut().material_accepted(&before);
    h.run();
    assert!(h.state().stale.ask);
    assert!(std::sync::Arc::ptr_eq(&moves, &h.state().doc.toolpaths[0].moves));
    click(&mut h, "Later");
    assert!(!h.state().stale.ask);
    assert!(std::sync::Arc::ptr_eq(&moves, &h.state().doc.toolpaths[0].moves), "still as it was");
    h.run();
    assert_eq!(h.state().stale.behind, [0], "and marked out of date");
    assert!(h.state_mut().output_problem(None).is_some());
    // Asked again, the answer can be now.
    h.state_mut().material_accepted(&before);
    h.run();
    click(&mut h, "Recalculate Now");
    assert!(!h.state().stale.all);
    assert!(!std::sync::Arc::ptr_eq(&moves, &h.state().doc.toolpaths[0].moves), "worked out");
    h.run();
    assert!(h.state().stale.behind.is_empty());
    assert_eq!(h.state_mut().output_problem(None), None);
    // With no toolpaths there's nothing to ask.
    h.state_mut().doc.toolpaths.clear();
    h.state_mut().doc.job.thickness += 0.1;
    h.state_mut().material_accepted(&before);
    assert!(!h.state().stale.ask);
}

#[test]
fn a_copied_piece_joins_the_toolpaths_of_what_it_came_from() {
    let (mut h, outline, hole, beside) = cut_piece();
    let moves = h.state().doc.toolpaths[0].moves.clone();
    h.state_mut().selected = vec![outline, hole];
    h.state_mut().copy_selected();
    h.state_mut().paste();
    // Pasted in place, then moved aside by a known distance.
    h.state_mut().translate_selected(4.0, 0.0);
    h.run();
    let copies = h.state().selected.clone();
    assert_eq!(copies.len(), 2);
    let (hole_copy, outline_copy) = (copies[1], copies[0]);
    assert_eq!(h.state().doc.toolpaths[0].op.source, [hole, hole_copy]);
    assert_eq!(h.state().doc.toolpaths[1].op.source, [outline, outline_copy]);
    // Not worked out yet, as for any change: it says so and waits.
    assert!(std::sync::Arc::ptr_eq(&moves, &h.state().doc.toolpaths[0].moves));
    assert_eq!(h.state().stale.behind, [0, 1]);
    h.state_mut().recalculate_all();
    h.run();
    assert!(h.state().stale.behind.is_empty());
    assert_eq!(h.state().doc.toolpaths[0].op.paths.len(), 2);
    // A shape in no piece stays out of it, however it's copied.
    h.state_mut().selected = vec![beside];
    h.state_mut().start_op(crate::cam::toolpath::OpKind::Drill);
    h.state_mut().calculate_op();
    h.state_mut().right = RightMode::List;
    h.state_mut().view3d = false;
    h.state_mut().selected = vec![beside];
    h.state_mut().copy_selected();
    h.state_mut().paste();
    h.run();
    assert_eq!(h.state().doc.toolpaths[2].op.source, [beside]);
    // Undo takes the copy back out of the toolpath.
    h.state_mut().selected = vec![outline, hole];
    h.state_mut().copy_selected();
    h.state_mut().paste();
    h.state_mut().do_undo();
    h.run();
    assert_eq!(h.state().doc.toolpaths[0].op.source, [hole, hole_copy]);
}

#[test]
fn the_toolpaths_of_one_piece_can_be_recalculated_from_the_list() {
    let (mut h, _, hole, beside) = cut_piece();
    // Something else is out of date too, and stays so.
    h.state_mut().selected = vec![beside];
    h.state_mut().start_op(crate::cam::toolpath::OpKind::Drill);
    h.state_mut().calculate_op();
    h.state_mut().right = RightMode::List;
    h.state_mut().view3d = false;
    h.state_mut().left_tab = crate::ui::app::LeftTab::Layers;
    h.state_mut().selected = vec![beside];
    h.state_mut().translate_selected(0.5, 0.0);
    h.state_mut().selected = vec![hole];
    h.state_mut().translate_selected(0.5, 0.0);
    h.run();
    assert_eq!(h.state().stale.behind, [0, 1, 2]);
    click(&mut h, "Recalculate for Piece 1");
    assert_eq!(h.state().stale.behind, [2]);
}

#[test]
fn a_toolpath_with_no_moves_is_not_written() {
    let (mut h, _, _, _) = cut_piece();
    assert_eq!(h.state_mut().output_problem(None), None);
    h.state_mut().doc.toolpaths[0].moves = std::sync::Arc::new(Vec::new());
    h.state_mut().doc.toolpaths[0].kept_moves = None;
    let name = h.state().doc.toolpaths[0].op.name.clone();
    let problem = h.state_mut().output_problem(None).unwrap();
    assert!(problem.contains("no moves") && problem.contains(&name), "{problem}");
    // Not if it isn't going in the file.
    assert_eq!(h.state_mut().output_problem(Some(1)), None);
}

#[test]
fn merging_keeps_each_part_together_in_toolpath_order() {
    let mut h = job_with_square([1.0, 1.0]);
    two_parts_in_two_toolpaths(&mut h);
    h.state_mut().open_merge_form();
    h.run();
    assert_eq!(h.state().tp_tools.merge.as_ref().unwrap().name, "Merged Toolpath 1");
    click(&mut h, "Merge");
    assert!(h.state().tp_tools.merge.is_none(), "{:?}", h.state().tp_tools.merge);
    let list = &h.state().doc.toolpaths;
    assert_eq!(list.len(), 3);
    assert!(!list[0].visible && !list[1].visible && list[2].visible, "only the merged one still shows");
    assert_eq!(list[2].op.name, "Merged Toolpath 1");
    assert!(list[2].op.merged);
    assert_eq!(h.state().selected_tp, Some(2));
    // Each part's hole, then its outline; no order ticked, so the parts stay as the toolpaths had them.
    assert_eq!(merged_depths(&h), [(2.0, -0.1), (1.0, -0.5), (7.0, -0.1), (6.0, -0.5)]);
    let moves = &h.state().doc.toolpaths[2].moves;
    assert_eq!(moves.first(), moves.last(), "out from home and back");
    assert!(moves[0].rapid);
    let cutting = |m: &[crate::cam::toolpath::Move]| m.iter().filter(|m| !m.rapid).count();
    let sources: usize = h.state().doc.toolpaths[..2].iter().map(|t| cutting(&t.moves)).sum();
    assert_eq!(cutting(moves), sources, "every cutting move is still there");
    // Any fast move across happens at the clearance height.
    let safe = h.state().doc.machine_on_job().safe_z;
    for w in moves.windows(2) {
        let across = (w[0].p[0] - w[1].p[0]).hypot(w[0].p[1] - w[1].p[1]) > 1e-9;
        if w[1].rapid && across && w[1].p != moves[0].p {
            assert!(w[0].p[2] >= safe - 1e-9 && w[1].p[2] >= safe - 1e-9, "{w:?}");
        }
    }
}

#[test]
fn merging_without_parts_can_mix_the_cuts_and_says_so() {
    let mut h = job_with_square([1.0, 1.0]);
    two_parts_in_two_toolpaths(&mut h);
    h.state_mut().tp_tools.merge_choices.by_part = false;
    h.state_mut().tp_tools.merge_choices.left_to_right = true;
    h.state_mut().open_merge_form();
    h.run();
    h.get_by_label("Warning: cuts can change order, within a toolpath and between toolpaths.");
    click(&mut h, "Merge");
    let depths = merged_depths(&h);
    assert_eq!(depths.len(), 4);
    assert_eq!(depths[0].0, 1.0, "the left-most first, whichever toolpath it was in");
    assert!(depths[1].0 < 3.0 && depths[3].0 > 5.0, "{depths:?}");
}

#[test]
fn merging_says_why_it_cannot() {
    let mut h = job_with_square([1.0, 1.0]);
    h.state_mut().open_merge_form();
    h.run();
    click(&mut h, "Merge");
    h.get_by_label("No Toolpaths");
    two_parts_in_two_toolpaths(&mut h);
    h.state_mut().doc.toolpaths[1].visible = false;
    h.run();
    click(&mut h, "Merge");
    h.get_by_label("Two visible toolpaths at least are needed to merge.");
    h.state_mut().doc.toolpaths[1].visible = true;
    h.state_mut().doc.toolpaths[1].op.tool.dia *= 2.0;
    h.run();
    click(&mut h, "Merge");
    h.get_by_label("All the toolpaths to merge must use the same tool. The visible ones don't.");
    h.state_mut().doc.toolpaths[1].op.tool.dia /= 2.0;
    h.state_mut().doc.toolpaths[1].moves = Default::default();
    h.run();
    click(&mut h, "Merge");
    assert_eq!(h.state().doc.toolpaths.len(), 2, "nothing was added");
    assert!(h.state().tp_tools.merge.as_ref().unwrap().problem.as_ref().unwrap().contains("Outlines"));
}

#[test]
fn a_merged_toolpath_warns_of_rates_and_stays_as_it_is() {
    let mut h = job_with_square([1.0, 1.0]);
    two_parts_in_two_toolpaths(&mut h);
    h.state_mut().doc.toolpaths[1].op.tool.feed *= 2.0;
    h.state_mut().open_merge_form();
    h.run();
    let name = h.state().doc.toolpaths[0].op.tool.name.clone();
    h.get_by_label(&format!(
        "These toolpaths have different feed rates or spindle speeds. The merged toolpath uses those of the first: {name}"
    ));
    click(&mut h, "Merge");
    let moves = h.state().doc.toolpaths[2].moves.clone();

    // Editing is refused, and calculating everything again leaves it alone.
    h.state_mut().selected_tp = Some(2);
    h.state_mut().edit_toolpath();
    assert!(h.state().message.as_ref().unwrap().contains("merged"));
    h.state_mut().message = None;
    h.state_mut().recalculate_all();
    h.run();
    assert_eq!(*h.state().doc.toolpaths[2].moves, *moves);

    // The next one gets the next free name, and the choices are remembered.
    h.state_mut().tp_tools.merge_choices.grid = true;
    h.state_mut().open_merge_form();
    h.run();
    assert_eq!(h.state().tp_tools.merge.as_ref().unwrap().name, "Merged Toolpath 2");
    assert!(h.state().tp_tools.merge_choices.grid);
}

#[test]
fn a_textures_maximums_and_stepover_can_be_sums() {
    let mut h = job_with_square([4.0, 4.0]);
    h.state_mut().doc.variables = vec![crate::formula::Variable { name: "grain".into(), value: 0.3 }];
    h.state_mut().start_op(crate::cam::toolpath::OpKind::Texture);
    if let RightMode::Op { op, .. } = &mut h.state_mut().right {
        op.tex_length[1] = 0.417;
    }
    h.run();
    h.get_all_by_value("0.417").next().unwrap().focus();
    h.run();
    for _ in 0..6 {
        h.key_press(egui::Key::Backspace);
    }
    h.run();
    h.get_all_by_value("").find(|n| n.is_focused()).unwrap().type_text("{grain}*2");
    h.run();
    h.run();
    let RightMode::Op { op, .. } = &h.state().right else { panic!("the toolpath form is open") };
    assert!((op.tex_length[1] - 0.6).abs() < 1e-9, "worked out: {}", op.tex_length[1]);
    assert_eq!(op.formulas.texture_length, "{grain}*2");
    let mut op = op.clone();
    op.formulas.texture_depth = "{grain}/3".into();
    op.formulas.stepover = "{grain}/2".into();
    let context = h.state().formula_context();
    assert!(op.formulas.apply(&mut op.clone(), &context).unwrap());
    op.formulas.clone().apply(&mut op, &context).unwrap();
    assert!((op.tex_cut[1] - 0.1).abs() < 1e-9 && (op.stepover - 0.15).abs() < 1e-9);
    assert!(op.formulas.uses("grain"));
}

/// Per pocket: BURIN_JOBS=<folder> cargo test raster_rows_by_pocket -- --ignored --nocapture
#[test]
#[ignore = "probe: set BURIN_JOBS=<folder of jobs> and run with --ignored"]
fn raster_rows_by_pocket() {
    let Ok(dir) = std::env::var("BURIN_JOBS") else { return };
    let mut files = Vec::new();
    let mut todo = vec![std::path::PathBuf::from(dir)];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                todo.push(p)
            } else if p.extension().is_some_and(|x| x == "crv3d") {
                files.push(p)
            }
        }
    }
    for file in files {
        let mut app = App::default();
        if app.open_project(&file).is_err() {
            continue;
        }
        for t in &app.doc.toolpaths {
            if t.op.kind != crate::cam::toolpath::OpKind::Pocket || !t.op.raster || t.op.raster_angle != 0.0 {
                continue;
            }
            let Some(saved) = &t.kept_moves else { continue };
            let step = if t.op.stepover > 0.0 { t.op.stepover } else { t.op.tool.dia * t.op.tool.stepover };
            let radius = t.op.tool.dia / 2.0 + t.op.allowance;
            let extra = if t.op.profile_pass == crate::cam::toolpath::ProfilePass::None { 0.0 } else { t.op.raster_allowance.abs() };
            println!("{} | {} | step {step} radius {radius} extra {extra}", file.file_name().unwrap().to_string_lossy(), t.op.name);
            let whole = crate::geom::bbox(&t.op.paths).unwrap();
            for (k, outer) in t.op.paths.iter().enumerate().filter(|(_, p)| p.closed) {
                let (lo, hi) = crate::geom::bbox(std::slice::from_ref(outer)).unwrap();
                // Rows whose middle is in this outline's box and inside it.
                let mut ys: Vec<f64> = saved
                    .windows(2)
                    .filter(|w| !w[1].rapid && (w[1].p[1] - w[0].p[1]).abs() < 1e-6 && (w[1].p[0] - w[0].p[0]).abs() > step * 0.5)
                    .filter_map(|w| {
                        let m = [(w[0].p[0] + w[1].p[0]) / 2.0, w[0].p[1]];
                        (m[0] > lo[0]
                            && m[0] < hi[0]
                            && m[1] > lo[1]
                            && m[1] < hi[1]
                            && crate::geom::inside_even_odd(std::slice::from_ref(outer), m))
                        .then_some(m[1])
                    })
                    .collect();
                ys.sort_by(f64::total_cmp);
                ys.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
                if ys.len() < 3 {
                    continue;
                }
                let ph = |v: f64| v.rem_euclid(step);
                let mut counts = std::collections::BTreeMap::new();
                for v in &ys {
                    *counts.entry((ph(*v) * 1000.0).round() as i64).or_insert(0) += 1;
                }
                let best = counts.iter().max_by_key(|(_, n)| **n).map(|(p, _)| *p as f64 / 1000.0).unwrap();
                let pred = |lo: [f64; 2], hi: [f64; 2], d: f64, f: f64| {
                    let (lo, hi) = ([lo[0] + d, lo[1] + d], [hi[0] - d, hi[1] - d]);
                    let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
                    ph(c[1] - (hi[0] - c[0]).hypot(hi[1] - c[1]) * f)
                };
                let offset_box = |level: f64| {
                    let field = crate::geom::Field::build_to(std::slice::from_ref(outer), t.op.tool.dia, 900, t.op.tool.dia / 64.0)?;
                    let loops: Vec<crate::geom::Path> = field.contours(level).into_iter().map(crate::geom::Path::closed).collect();
                    crate::geom::bbox(&loops)
                };
                for t in [0.0, 0.01, 0.0254, 0.05] {
                    if let Some((a, b)) = offset_box(radius + extra - t) {
                        println!(
                            "    off-clear-{t} pred+half {:.4} (saved {best:.4})",
                            (pred(a, b, 0.0, 1.05) + step / 2.0).rem_euclid(step)
                        );
                    }
                }
                println!("  path {k} box {:.3},{:.3} {:.3},{:.3} rows {} saved phase {best:.4} | own raw {:.4} rad {:.4} clear {:.4} | whole clear {:.4} | lo+rad {:.4} lo+clear {:.4} centre {:.4}",
                    lo[0], lo[1], hi[0], hi[1], ys.len(), pred(lo, hi, 0.0, 1.05), pred(lo, hi, radius, 1.05), pred(lo, hi, radius + extra, 1.05), pred(whole.0, whole.1, radius + extra, 1.05), ph(lo[1] + radius), ph(lo[1] + radius + extra), ph((lo[1] + hi[1]) / 2.0));
            }
        }
    }
}

/// One toolpath's moves, for looking closely: BURIN_JOB=<file> BURIN_TP=<name> cargo test one_toolpath_moves -- --ignored --nocapture
#[test]
#[ignore = "probe: set BURIN_JOB=<job file> and BURIN_TP=<toolpath name> and run with --ignored"]
fn one_toolpath_moves() {
    let (Ok(file), Ok(name)) = (std::env::var("BURIN_JOB"), std::env::var("BURIN_TP")) else { return };
    let mut app = App::default();
    app.open_project(std::path::Path::new(&file)).unwrap();
    let t = app.doc.toolpaths.iter().find(|t| t.op.name == name).unwrap();
    let job = crate::cam::toolpath::JobSize { width: app.doc.job.width, height: app.doc.job.height, thickness: app.doc.job.thickness };
    let mine = crate::cam::toolpath::generate(&t.op, app.doc.machine_on_job(), &job, None).unwrap();
    println!("home on job {:?}", app.doc.machine_on_job().home);
    for (k, path) in t.op.paths.iter().enumerate() {
        let (lo, hi) = crate::geom::bbox(std::slice::from_ref(path)).unwrap();
        println!(
            "  shape {k}: start {:?} closed {} box {:?} {:?}",
            path.pts[0].map(|v| v.round()),
            path.closed,
            lo.map(|v| v.round()),
            hi.map(|v| v.round())
        );
    }
    println!(
        "shapes {} closed {} side {:?} order {:?} start_at {:?} cut {} pass {}",
        t.op.paths.len(),
        t.op.paths.iter().filter(|p| p.closed).count(),
        t.op.side,
        t.op.order_choices,
        t.op.start_at,
        t.op.cut_depth,
        t.op.tool.pass_depth
    );
    for (label, m) in [("saved", t.kept_moves.as_ref().unwrap().as_slice()), ("burin", mine.as_slice())] {
        let rapids = m.iter().filter(|x| x.rapid).count();
        let zs: Vec<f64> = m.iter().filter(|x| x.rapid).map(|x| x.p[2]).collect();
        let lowest = zs.iter().copied().fold(f64::MAX, f64::min);
        println!("{label}: {} moves, {rapids} rapid, lowest rapid z {lowest:.3}", m.len());
        for w in m.windows(2).filter(|w| w[0].rapid != w[1].rapid).take(16) {
            println!(
                "   {:?} -> {:?} ({})",
                w[0].p.map(|v| (v * 100.0).round() / 100.0),
                w[1].p.map(|v| (v * 100.0).round() / 100.0),
                if w[1].rapid { "lift" } else { "down" }
            );
        }
    }
}

/// A V-Carve saved with a clearing tool comes as two toolpaths; the clearing one clears the flat,
/// which starts where the V reaches the flat depth. Opened, it keeps that far off the letters, as
/// the saved rings do (a 90° V-bit at a 1 mm flat: 1 mm, then the clearing tool's radius), and
/// Burin's cut lies on the saved one. (The job stays out of the repository; without it the test
/// says it was skipped.)
#[test]
fn a_vcarve_clearing_pocket_keeps_off_the_letters_by_the_flat() {
    let Some(file) = local_job("vcarve-degagement.crv3d") else { return };
    let mut app = App::default();
    app.open_project(&file).unwrap();
    let carve =
        app.doc.toolpaths.iter().find(|t| t.op.kind == crate::cam::toolpath::OpKind::VCarve && t.op.clearance_tool.is_some()).unwrap();
    let t = app.doc.toolpaths.iter().find(|t| t.op.kind == crate::cam::toolpath::OpKind::Pocket && t.op.name == carve.op.name).unwrap();
    assert!((t.op.allowance - 1.0).abs() < 1e-6, "{}", t.op.allowance);
    let saved = t.kept_moves.as_ref().unwrap();
    let mine = crate::cam::toolpath::generate(
        &t.op,
        app.doc.machine_on_job(),
        &crate::cam::toolpath::JobSize { width: app.doc.job.width, height: app.doc.job.height, thickness: app.doc.job.thickness },
        None,
    )
    .unwrap();
    let kept: Vec<[f64; 2]> = saved.iter().filter(|m| !m.rapid && m.p[2] < 0.0).map(|m| [m.p[0], m.p[1]]).collect();
    let mut worst = 0f64;
    for m in mine.iter().filter(|m| !m.rapid && m.p[2] < 0.0) {
        let near = kept.windows(2).map(|w| crate::geom::dist2_seg([m.p[0], m.p[1]], w[0], w[1])).fold(f64::MAX, f64::min).sqrt();
        worst = worst.max(near);
    }
    assert!(worst < 0.1, "a cut of Burin's lies {worst:.3} from the saved ones");
}

/// With a toolpath's form open, the shapes to cut can still be picked: the look-alikes of the one
/// picked, then a whole group of shapes alike, then another added with Shift and taken away again.
#[test]
fn the_shapes_to_cut_are_picked_from_the_toolpath_form() {
    let mut h = job_with_square([5.0, 5.0]);
    let square = h.state().selected[0];
    let holes: Vec<u64> = [[2.0, 2.0], [8.0, 2.0], [2.0, 8.0]]
        .iter()
        .map(|c| {
            h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle(*c, 0.25))], Prim::Circle { c: *c, r: 0.25 })
        })
        .collect();
    h.state_mut().selected = vec![holes[0]];
    h.state_mut().start_op(crate::cam::toolpath::OpKind::Pocket);
    h.run();
    // The form's own button (the drawing tab may show one too).
    let at = h.get_all_by_label("Select similar shapes").map(|n| n.rect().center()).max_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
    click_at(&mut h, at);
    let mut picked = h.state().selected.clone();
    picked.sort();
    assert_eq!(picked, holes);
    click(&mut h, "Pick by groups of shapes alike");
    // The square's own line picks it alone.
    let line = h.get_by_label_contains("1 x ").rect().center();
    click_at(&mut h, line);
    assert_eq!(h.state().selected, vec![square]);
    // Shift adds the holes' line, then takes it away again.
    let holes_line = h.get_by_label_contains("3 x ").rect().center();
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
    click_at(&mut h, holes_line);
    assert_eq!(h.state().selected.len(), 4);
    click_at(&mut h, holes_line);
    assert_eq!(h.state().selected, vec![square]);
    assert!(matches!(h.state().right, RightMode::Op { .. }), "the form stays open");
    // Calculated now, the toolpath cuts the shapes picked from its form.
    click_at(&mut h, holes_line);
    h.state_mut().calculate_op();
    h.run();
    assert_eq!(h.state().doc.toolpaths.last().unwrap().op.paths.len(), 4);
}

/// On one thread, as in the web version, Calculate first puts its progress bar on the screen and
/// only works out the toolpath on a later frame, so the page shows something instead of freezing.
#[test]
fn on_one_thread_the_bar_shows_before_the_work() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().one_thread = true;
    h.state_mut().background_recalc = true;
    h.state_mut().start_op(crate::cam::toolpath::OpKind::Pocket);
    h.run();
    h.state_mut().calculate_from_form();
    h.step();
    h.step();
    assert!(h.state().recalc.is_some(), "still to do");
    assert!(h.state().doc.toolpaths.is_empty(), "nothing worked out before the bar was seen");
    h.get_by_label("Calculating toolpaths");
    for _ in 0..6 {
        h.run();
    }
    assert!(h.state().recalc.is_none());
    assert_eq!(h.state().doc.toolpaths.len(), 1);
}

/// A new V-Carve starts with a tool it can carve with, never an end mill or a drill.
#[test]
fn a_new_vcarve_starts_with_a_carving_tool() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().start_op(crate::cam::toolpath::OpKind::VCarve);
    h.run();
    let RightMode::Op { op, .. } = &h.state().right else { panic!("the form is open") };
    assert!(crate::ui::panels::vcarve_can_use(op.tool.kind), "{:?}", op.tool.kind);
}

/// A V-Carve clears its flats with an end mill, a ball nose or an engraving tool, never a V-bit
/// or a drill.
#[test]
fn a_vcarve_clearing_tool_is_flat_round_or_engraving() {
    use crate::model3d::relief::ToolKind::*;
    use crate::ui::panels::vcarve_clearing_can_use as ok;
    assert!(ok(EndMill) && ok(BallNose) && ok(Engraving));
    assert!(!ok(VBit) && !ok(Drill));
}

/// A saved contour follows its shape when its cut runs a tool radius away all round, and doesn't
/// when it was made from a shape somewhere else.
#[test]
fn a_saved_contour_made_from_another_shape_is_told_apart() {
    use crate::cam::toolpath::Move;
    use crate::geom::Path;
    let square = Path::closed(vec![[0.0, 0.0], [20.0, 0.0], [20.0, 20.0], [0.0, 20.0]]);
    let around = |dx: f64| -> Vec<Move> {
        let mut m = vec![Move { p: [-1.5 + dx, -1.5, 5.0], rapid: true, join: false }];
        for q in [[-1.5, -1.5], [21.5, -1.5], [21.5, 21.5], [-1.5, 21.5], [-1.5, -1.5]] {
            m.push(Move { p: [q[0] + dx, q[1], -3.0], rapid: false, join: false });
        }
        m
    };
    assert!(crate::ui::app::kept_moves_follow(std::slice::from_ref(&square), &around(0.0), 1.5 + 1.0));
    assert!(!crate::ui::app::kept_moves_follow(std::slice::from_ref(&square), &around(3.5), 1.5 + 1.0));
    // A hole too narrow for the tool isn't cut at all, and that's no sign of another drawing.
    let hole = Path::closed(crate::geom::circle([50.0, 50.0], 1.0));
    assert!(crate::ui::app::kept_moves_follow(&[square, hole], &around(0.0), 1.5 + 1.0));
}

/// Tabs put by hand: "Place by hand" starts from the tabs spread
/// evenly; a click on the shape puts one there, a click on a tab takes it off, and a tab dragged
/// slides along the shape.
#[test]
fn tabs_are_put_on_taken_off_and_slid_by_hand() {
    let (mut h, _) = profile_of_square();
    h.state_mut().show_advanced = true;
    h.state_mut().edit_toolpath();
    h.run();
    if let RightMode::Op { op, .. } = &mut h.state_mut().right {
        op.tabs = true;
        op.tab_count = 2;
    }
    h.run();
    click(&mut h, "Place by hand");
    let spots = |h: &Harness<'static, App>| match &h.state().right {
        RightMode::Op { op, .. } => (op.tab_spots.clone(), op.paths.clone()),
        _ => panic!("the form is open"),
    };
    let (start, paths) = spots(&h);
    assert_eq!(start.len(), 2, "two tabs spread evenly to start from");
    // A place on the shape away from both tabs: a corner.
    let corner = paths[0].pts[0];
    let at = h.state().to_screen(corner);
    click_at(&mut h, at);
    let (now, _) = spots(&h);
    assert_eq!(now.len(), 3, "a tab put at the corner");
    assert!((now[2][0] - corner[0]).hypot(now[2][1] - corner[1]) < 0.05);
    // A click on it takes it off again.
    click_at(&mut h, at);
    assert_eq!(spots(&h).0.len(), 2);
    // Dragged, the first tab slides to the place on the shape nearest the pointer.
    let from = h.state().to_screen(start[0]);
    let target = paths[0].pts[1];
    let to = h.state().to_screen([target[0] + 0.3, target[1] + 0.3]);
    drag(&mut h, from, to);
    let (moved, _) = spots(&h);
    assert!((moved[0][0] - target[0]).hypot(moved[0][1] - target[1]) < 0.35, "{:?} against {target:?}", moved[0]);
    assert!(crate::cam::toolpath::nearest_on_paths(&paths, moved[0]).unwrap().1 < 1e-6, "still on the shape");
}

/// Tabs put on a shape go with it when it is moved and the toolpath recalculated.
#[test]
fn tabs_put_on_a_shape_follow_it_when_it_moves() {
    let (mut h, _) = profile_of_square();
    let edge = h.state().doc.toolpaths[0].op.paths[0].pts.clone();
    let mid = [(edge[0][0] + edge[1][0]) / 2.0, (edge[0][1] + edge[1][1]) / 2.0];
    {
        let a = h.state_mut();
        a.doc.toolpaths[0].op.tabs = true;
        a.doc.toolpaths[0].op.tab_spots = vec![mid];
        for q in a.doc.vectors[0].paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
            q[0] += 1.0;
            q[1] += 2.0;
        }
    }
    h.run();
    h.get_by_label("Recalculate all toolpaths").click();
    h.run();
    for _ in 0..200 {
        if h.state().recalc.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        h.run();
    }
    let spots = &h.state().doc.toolpaths[0].op.tab_spots;
    assert_eq!(spots.len(), 1);
    assert!((spots[0][0] - mid[0] - 1.0).abs() < 1e-9 && (spots[0][1] - mid[1] - 2.0).abs() < 1e-9, "{spots:?} from {mid:?}");
}

/// The person's picture: the visible toolpaths copied in rows and columns, by a step from copy to
/// copy or by the gap between them, each toolpath's copies together or each copy finished in turn.
#[test]
fn toolpaths_copied_in_a_grid() {
    let plunges = |m: &[crate::cam::toolpath::Move]| -> Vec<[f64; 2]> {
        m.windows(2).filter(|w| w[0].rapid && !w[1].rapid).map(|w| [w[1].p[0], w[1].p[1]]).collect()
    };
    let cutting = |m: &[crate::cam::toolpath::Move]| m.iter().filter(|m| !m.rapid).count();
    let mut h = job_with_square([1.0, 1.0]);
    two_parts_in_two_toolpaths(&mut h);
    let before: Vec<usize> = h.state().doc.toolpaths.iter().map(|t| cutting(&t.moves)).collect();
    h.state_mut().open_array_form();
    h.run();
    h.get_by_label("Copy Toolpaths in a Grid");
    {
        let f = h.state_mut().tp_tools.array.as_mut().unwrap();
        assert_eq!(f.name, "Toolpath Array 1");
        // The copies don't overlap to begin with: the cuts span 8 by 3.
        assert!(f.x > 8.0 && f.y > 3.0, "{f:?}");
        (f.rows, f.columns, f.x, f.y) = (2, 3, 20.0, 10.0);
    }
    h.run();
    click(&mut h, "Calculate");
    assert!(h.state().tp_tools.array.is_none(), "{:?}", h.state().tp_tools.array);
    let list = &h.state().doc.toolpaths;
    assert_eq!(list.len(), 4, "one new toolpath for each one copied");
    assert!(!list[0].visible && !list[1].visible && list[2].visible && list[3].visible);
    assert_eq!(list[2].op.name, "Toolpath Array 1 - Holes");
    assert!(list[2].op.merged && list[2].kept_moves.is_some(), "kept as made when recalculating");
    assert_eq!(cutting(&list[2].moves), before[0] * 6);
    assert_eq!(cutting(&list[3].moves), before[1] * 6);
    // Along the bottom row, then back along the next one up.
    let p = plunges(&list[2].moves);
    assert_eq!(&p[..6], &[[2.0, 2.0], [7.0, 2.0], [22.0, 2.0], [27.0, 2.0], [42.0, 2.0], [47.0, 2.0]]);
    assert_eq!(&p[6..8], &[[42.0, 12.0], [47.0, 12.0]]);

    // Each copy finished in turn; the two toolpaths share a tool, so one toolpath per copy.
    let mut h = job_with_square([1.0, 1.0]);
    two_parts_in_two_toolpaths(&mut h);
    h.state_mut().open_array_form();
    {
        let f = h.state_mut().tp_tools.array.as_mut().unwrap();
        (f.rows, f.columns, f.gap, f.x, f.y, f.fewer_tool_changes) = (1, 2, true, 2.0, 0.0, false);
    }
    h.run();
    click(&mut h, "Calculate");
    let list = &h.state().doc.toolpaths;
    assert_eq!(list.len(), 4, "{:?}", list.iter().map(|t| &t.op.name).collect::<Vec<_>>());
    assert_eq!(cutting(&list[2].moves), before[0] + before[1]);
    // A gap of 2 after cuts 8 wide: the next copy 10 further on, its hole then its outline.
    assert_eq!(plunges(&list[3].moves)[..2], [[12.0, 2.0], [11.0, 1.0]]);

    // Nothing showing: it says so.
    h.state_mut().doc.toolpaths.iter_mut().for_each(|t| t.visible = false);
    h.state_mut().open_array_form();
    h.run();
    h.get_by_label("No visible toolpaths!");
}

/// The person's request: toolpath groups. The visible toolpaths go in a group, listed under it;
/// one can be moved out and back, the group renamed, folded, taken apart or deleted.
#[test]
fn toolpaths_can_be_grouped() {
    let mut h = job_with_square([1.0, 1.0]);
    two_parts_in_two_toolpaths(&mut h);
    // A third toolpath, hidden, stays out of the group.
    let mut third = h.state().doc.toolpaths[0].clone();
    third.op.name = "Drill".into();
    third.visible = false;
    h.state_mut().doc.toolpaths.insert(1, third);
    h.state_mut().persona = crate::ui::app::Persona::Machining;
    h.state_mut().right_open = true;
    h.state_mut().right = RightMode::List;
    h.run();
    click(&mut h, "Group the visible toolpaths");
    let names =
        |h: &Harness<'static, App>| h.state().doc.toolpaths.iter().map(|t| (t.op.name.clone(), t.group.clone())).collect::<Vec<_>>();
    let g = Some("Group 1".to_string());
    // Kept together, where the first one was.
    assert_eq!(names(&h), [("Holes".into(), g.clone()), ("Outlines".into(), g.clone()), ("Drill".into(), None)]);
    h.get_by_label("Group 1");
    // Folded: its toolpaths leave the list.
    h.get_by_label("Holes");
    click(&mut h, "Group 1");
    assert!(h.query_by_label("Holes").is_none());
    click(&mut h, "Group 1");
    h.get_by_label("Holes");
    // The drill goes in the group, at its end; then out again, after it.
    h.state_mut().put_in_group(2, g.clone());
    assert_eq!(names(&h)[2], ("Drill".into(), g.clone()));
    h.state_mut().take_out_of_group(0);
    assert_eq!(names(&h), [("Outlines".into(), g.clone()), ("Drill".into(), g.clone()), ("Holes".into(), None)]);
    // Hiding the group hides its toolpaths.
    h.run();
    h.state_mut().rename_toolpath_group("Group 1", "Cuts");
    h.run();
    h.get_by_label("Cuts");
    assert!(h.state().doc.toolpaths[..2].iter().all(|t| t.group.as_deref() == Some("Cuts")));
    // Saved and read back, the group stays.
    let text = serde_json::to_string(&h.state().doc).unwrap();
    let back: crate::ui::app::Doc = serde_json::from_str(&text).unwrap();
    assert_eq!(back.toolpaths[0].group.as_deref(), Some("Cuts"));
    // Ungrouped, then grouped again and deleted with its toolpaths.
    h.state_mut().ungroup_toolpaths("Cuts");
    assert!(h.state().doc.toolpaths.iter().all(|t| t.group.is_none()));
    h.state_mut().put_in_group(0, None);
    let name = h.state().doc.toolpaths.iter().find_map(|t| t.group.clone()).unwrap();
    h.state_mut().delete_toolpath_group(&name);
    assert_eq!(h.state().doc.toolpaths.len(), 2);
}

/// The person's request: a toolpath group can optimise its order. In the machine file all its
/// drillings go together, always to the nearest hole next, then all its profiles the same way.
#[test]
fn an_optimised_group_takes_the_nearest_cut_across_its_toolpaths() {
    use crate::cam::toolpath::{Move, OpKind};
    let mut h = job_with_square([5.0, 5.0]);
    let tool = crate::cam::toolpath::default_tools()[0].clone();
    let holes = |xs: &[f64]| {
        let mut m = vec![Move { p: [0.0, 0.0, 0.8], rapid: true, join: false }];
        for x in xs {
            m.push(Move { p: [*x, 1.0, 0.2], rapid: true, join: false });
            m.push(Move { p: [*x, 1.0, -0.2], rapid: false, join: false });
            m.push(Move { p: [*x, 1.0, 0.8], rapid: true, join: false });
        }
        std::sync::Arc::new(m)
    };
    let tp = |name: &str, kind: OpKind, xs: &[f64]| {
        let mut op = crate::cam::toolpath::blank_op(kind, name.into(), tool.clone(), 0.5, Vec::new());
        op.merged = true;
        let moves = holes(xs);
        crate::ui::app::Toolpath {
            group: Some("Parts".into()),
            op,
            visible: true,
            color: [0, 0, 0],
            moves: moves.clone(),
            kept_moves: Some(moves),
            kept_steps: None,
            face: 0,
            sheet: 0,
        }
    };
    h.state_mut().doc.toolpaths =
        vec![tp("Drill A", OpKind::Drill, &[1.0, 9.0]), tp("Drill B", OpKind::Drill, &[2.0, 8.0]), tp("Outline", OpKind::Profile, &[5.0])];
    let entries = |list: &[crate::ui::app::Toolpath]| -> Vec<Vec<f64>> {
        list.iter().map(|t| t.moves.windows(2).filter(|w| w[0].rapid && !w[1].rapid).map(|w| w[1].p[0]).collect()).collect()
    };
    let chosen: Vec<crate::ui::app::Toolpath> = h.state().doc.toolpaths.clone();
    let refs: Vec<&crate::ui::app::Toolpath> = chosen.iter().collect();
    assert!(h.state().optimized_for_output(&refs).is_none(), "not asked for");
    h.state_mut().set_group_optimized("Parts", true);
    let out = h.state().optimized_for_output(&refs).unwrap();
    // The drillings and the outline as one (the same cutter), nearest first from home.
    // All three share the cutter: one run, nearest hole first, the outline's spot on the way.
    assert_eq!(entries(&out), [vec![1.0, 2.0, 5.0, 8.0, 9.0]]);
    assert_eq!(out[0].op.name, format!("Parts - {}", h.state().doc.toolpaths[0].op.tool.name));
    // Every cutting move is still there.
    let cutting = |l: &[crate::ui::app::Toolpath]| l.iter().map(|t| t.moves.iter().filter(|m| !m.rapid).count()).sum::<usize>();
    assert_eq!(cutting(&out), cutting(&chosen));
    // The machine file follows that order.
    let text = h.state().gcode_text(None).unwrap();
    let xs: Vec<f64> = text
        .lines()
        .filter(|l| l.contains("Z-0.2"))
        .filter_map(|l| {
            let before = text.lines().take_while(|k| *k != l).filter(|k| k.contains('X')).last()?;
            before.split_whitespace().find_map(|t| t.strip_prefix('X')).and_then(|v| v.parse().ok())
        })
        .collect();
    assert_eq!(xs, [1.0, 2.0, 5.0, 8.0, 9.0], "{text}");
    // Renamed, the group stays optimised; ungrouped, it doesn't.
    h.state_mut().rename_toolpath_group("Parts", "Batch");
    assert!(h.state().group_optimized("Batch") && !h.state().group_optimized("Parts"));
    h.state_mut().ungroup_toolpaths("Batch");
    assert!(h.state().doc.optimized_groups.is_empty());
}

/// The person's report: the group optimisation worked badly. Each part's cuts stay together in
/// their order (a pass then the deeper one), and only the parts are put nearest first.
#[test]
fn an_optimised_group_keeps_each_parts_passes_in_order() {
    use crate::cam::toolpath::{Move, OpKind};
    let mut h = job_with_square([5.0, 5.0]);
    let tool = crate::cam::toolpath::default_tools()[0].clone();
    // Two squares cut in two passes each, the far one listed first.
    let square = |x: f64, z: f64| -> Vec<Move> {
        let mut m = vec![Move { p: [x, 1.0, 0.2], rapid: true, join: false }, Move { p: [x, 1.0, z], rapid: false, join: false }];
        for p in [[x + 1.0, 1.0], [x + 1.0, 2.0], [x, 2.0], [x, 1.0]] {
            m.push(Move { p: [p[0], p[1], z], rapid: false, join: false });
        }
        m.push(Move { p: [x, 1.0, 0.8], rapid: true, join: false });
        m
    };
    let mut moves = vec![Move { p: [0.0, 0.0, 0.8], rapid: true, join: false }];
    for x in [8.0, 2.0] {
        moves.extend(square(x, -0.1));
        moves.extend(square(x, -0.2));
    }
    let moves = std::sync::Arc::new(moves);
    let mut op = crate::cam::toolpath::blank_op(OpKind::Pocket, "Pockets".into(), tool, 0.2, Vec::new());
    op.merged = true;
    h.state_mut().doc.toolpaths = vec![crate::ui::app::Toolpath {
        group: Some("G".into()),
        op,
        visible: true,
        color: [0, 0, 0],
        moves: moves.clone(),
        kept_moves: Some(moves),
        kept_steps: None,
        face: 0,
        sheet: 0,
    }];
    h.state_mut().set_group_optimized("G", true);
    let chosen = h.state().doc.toolpaths.clone();
    let refs: Vec<&crate::ui::app::Toolpath> = chosen.iter().collect();
    let out = h.state().optimized_for_output(&refs).unwrap();
    let plunges: Vec<[f64; 2]> = out[0]
        .moves
        .windows(2)
        .filter(|w| w[0].p[2] > w[1].p[2] && !w[1].rapid && w[1].p[2] < 0.0)
        .map(|w| [w[1].p[0], w[1].p[2]])
        .collect();
    // The near square first, its shallow pass then its deep one; then the far square the same way.
    assert_eq!(plunges, [[2.0, -0.1], [2.0, -0.2], [8.0, -0.1], [8.0, -0.2]], "{:?}", out[0].moves);
}

/// The person's request: toolpaths move in the list by dragging, into and out of groups; the
/// drawing constraints show or hide from the view's toolbar; a click on a dimension opens it.
#[test]
fn toolpaths_are_dragged_in_the_list_and_constraints_toggle() {
    let mut h = job_with_square([1.0, 1.0]);
    two_parts_in_two_toolpaths(&mut h);
    let mut third = h.state().doc.toolpaths[0].clone();
    third.op.name = "Drill".into();
    h.state_mut().doc.toolpaths.push(third);
    h.state_mut().persona = crate::ui::app::Persona::Machining;
    h.state_mut().right_open = true;
    h.state_mut().right = RightMode::List;
    h.run();
    let names =
        |h: &Harness<'static, App>| h.state().doc.toolpaths.iter().map(|t| (t.op.name.clone(), t.group.clone())).collect::<Vec<_>>();
    // Drill dragged above Holes.
    let from = h.get_by_label("Drill").rect().center();
    let holes = h.get_by_label("Holes").rect();
    drag(&mut h, from, egui::pos2(holes.center().x, holes.top() + 2.0));
    assert_eq!(names(&h).iter().map(|n| n.0.as_str()).collect::<Vec<_>>(), ["Drill", "Holes", "Outlines"]);
    // Holes and Outlines in a group; Drill dropped on the group's line goes in it, at its end.
    h.state_mut().put_in_group(1, Some("G".into()));
    h.state_mut().put_in_group(2, Some("G".into()));
    h.run();
    let from = h.get_by_label("Drill").rect().center();
    let line = h.get_by_label("G").rect().center();
    drag(&mut h, from, line);
    assert_eq!(names(&h), [("Holes".into(), Some("G".into())), ("Outlines".into(), Some("G".into())), ("Drill".into(), Some("G".into()))]);
    // Dragged under the list, it leaves the group, last.
    let from = h.get_by_label("Holes").rect().center();
    let below = h.get_by_label("Drill").rect().center() + vec2(0.0, 60.0);
    drag(&mut h, from, below);
    assert_eq!(names(&h)[2], ("Holes".into(), None));
    // The constraints' button, with the sketch tools of the drawing panel.
    h.state_mut().persona = crate::ui::app::Persona::Design;
    h.state_mut().left_tab = crate::ui::app::LeftTab::Drawing;
    h.run();
    assert!(h.state().rules.shown);
    click(&mut h, "Show the drawing constraints");
    assert!(!h.state().rules.shown);
}

/// The optimised order shows in the carve preview and in the machining time, not only in the file.
#[test]
fn the_optimised_order_is_carved_and_timed() {
    use crate::cam::toolpath::{Move, OpKind};
    let mut h = job_with_square([5.0, 5.0]);
    let tool = crate::cam::toolpath::default_tools()[0].clone();
    let holes = |xs: &[f64]| {
        let mut m = vec![Move { p: [0.0, 0.0, 0.8], rapid: true, join: false }];
        for x in xs {
            m.push(Move { p: [*x, 1.0, 0.2], rapid: true, join: false });
            m.push(Move { p: [*x, 1.0, -0.2], rapid: false, join: false });
            m.push(Move { p: [*x, 1.0, 0.8], rapid: true, join: false });
        }
        std::sync::Arc::new(m)
    };
    let tp = |name: &str, xs: &[f64]| {
        let mut op = crate::cam::toolpath::blank_op(OpKind::Drill, name.into(), tool.clone(), 0.5, Vec::new());
        op.merged = true;
        let moves = holes(xs);
        crate::ui::app::Toolpath {
            group: Some("Parts".into()),
            op,
            visible: true,
            color: [0, 0, 0],
            moves: moves.clone(),
            kept_moves: Some(moves),
            kept_steps: None,
            face: 0,
            sheet: 0,
        }
    };
    // Holes far enough apart for the travel to count.
    h.state_mut().doc.toolpaths = vec![tp("Drill A", &[100.0, 900.0]), tp("Drill B", &[200.0, 800.0])];
    // Each joined the way Burin joins a toolpath's cuts, as real toolpaths are.
    let machine = h.state().doc.machine_on_job();
    for t in h.state_mut().doc.toolpaths.iter_mut() {
        let joined = std::sync::Arc::new(crate::cam::toolpath::merged_moves(
            &[t.moves.as_slice()],
            Default::default(),
            true,
            machine,
            t.op.tool.metric,
        ));
        t.moves = joined.clone();
        t.kept_moves = Some(joined);
    }
    h.state_mut().set_group_optimized("Parts", true);
    // The preview carves the two drillings as one, in the file's order.
    h.state_mut().preview(vec![0, 1]);
    assert_eq!(h.state().carve.anim.staged.len(), 1);
    assert_eq!(h.state().queued(0).map(|t| t.op.name.as_str()), Some("Parts - Drilling"));
    assert_eq!(h.state().carve.anim.staged[0].0, 0, "coloured as the first toolpath of the group");
    h.state_mut().finish_preview();
    assert!(!h.state().carve.anim.playing);
    // The machining time gives the shorter order too.
    let rapid = crate::cam::toolpath::RAPID_RATE_MM;
    let list = h.state().doc.toolpaths.clone();
    let refs: Vec<&crate::ui::app::Toolpath> = list.iter().collect();
    let plain: f64 = list.iter().map(|t| h.state().toolpath_seconds(t, rapid)).sum();
    let optimised: f64 = h.state().optimized_for_output(&refs).unwrap().iter().map(|t| h.state().toolpath_seconds(t, rapid)).sum();
    assert!(optimised < plain, "{optimised} < {plain}");
    h.state_mut().time_open = true;
    h.run();
    h.get_by_label_contains("saved by the optimised groups");
    // Without optimised groups nothing is staged.
    h.state_mut().set_group_optimized("Parts", false);
    h.state_mut().preview(vec![0, 1]);
    assert!(h.state().carve.anim.staged.is_empty());
}

/// The person's report: the group optimisation wasn't good enough. Now a group works tool by tool
/// and, with each tool, part by part: a part's pocket passes then its outline (as listed), then the
/// nearest part, even when the pocket and the outline are separate toolpaths of different kinds.
#[test]
fn an_optimised_group_works_part_by_part_with_each_tool() {
    use crate::cam::toolpath::{Move, OpKind};
    let mut h = job_with_square([5.0, 5.0]);
    let mill = crate::cam::toolpath::default_tools()[0].clone();
    let mut drill = mill.clone();
    drill.name = "Drill bit".into();
    drill.dia = mill.dia * 0.5;
    let square = |x: f64, size: f64, z: f64| -> Vec<Move> {
        let mut m = vec![Move { p: [x, 100.0, 5.0], rapid: true, join: false }, Move { p: [x, 100.0, z], rapid: false, join: false }];
        for p in [[x + size, 100.0], [x + size, 100.0 + size], [x, 100.0 + size], [x, 100.0]] {
            m.push(Move { p: [p[0], p[1], z], rapid: false, join: false });
        }
        m.push(Move { p: [x, 100.0, 5.0], rapid: true, join: false });
        m
    };
    let home = Move { p: [0.0, 0.0, 10.0], rapid: true, join: false };
    let path = |parts: Vec<Vec<Move>>| {
        let mut m = vec![home];
        m.extend(parts.into_iter().flatten());
        std::sync::Arc::new(m)
    };
    // Three parts along X, listed far first: pockets (two passes) inside outlines.
    let xs = [600.0, 100.0, 350.0];
    let pockets = path(xs.iter().flat_map(|x| vec![square(x + 10.0, 30.0, -2.0), square(x + 10.0, 30.0, -4.0)]).collect());
    let outlines = path(xs.iter().map(|x| square(*x, 50.0, -6.0)).collect());
    let holes = path(
        xs.iter()
            .map(|x| {
                vec![
                    Move { p: [x + 45.0, 145.0, 5.0], rapid: true, join: false },
                    Move { p: [x + 45.0, 145.0, -6.0], rapid: false, join: false },
                    Move { p: [x + 45.0, 145.0, 5.0], rapid: true, join: false },
                ]
            })
            .collect(),
    );
    let tp = |name: &str, kind: OpKind, tool: &crate::cam::toolpath::Tool, moves: std::sync::Arc<Vec<Move>>| {
        let mut op = crate::cam::toolpath::blank_op(kind, name.into(), tool.clone(), 6.0, Vec::new());
        op.merged = true;
        crate::ui::app::Toolpath {
            group: Some("Batch".into()),
            op,
            visible: true,
            color: [0, 0, 0],
            moves: moves.clone(),
            kept_moves: Some(moves),
            kept_steps: None,
            face: 0,
            sheet: 0,
        }
    };
    h.state_mut().doc.toolpaths = vec![
        tp("Holes", OpKind::Drill, &drill, holes),
        tp("Pockets", OpKind::Pocket, &mill, pockets),
        tp("Outlines", OpKind::Profile, &mill, outlines),
    ];
    h.state_mut().set_group_optimized("Batch", true);
    let chosen = h.state().doc.toolpaths.clone();
    let refs: Vec<&crate::ui::app::Toolpath> = chosen.iter().collect();
    let out = h.state().optimized_for_output(&refs).unwrap();
    // One toolpath per tool: the drill first (listed first), then the end mill's pockets and outlines.
    assert_eq!(out.len(), 2);
    assert_eq!(out[0].op.name, "Holes");
    assert_eq!(out[1].op.name, format!("Batch - {}", mill.name));
    let plunges = |t: &crate::ui::app::Toolpath| -> Vec<(f64, f64)> {
        t.moves
            .windows(2)
            .filter(|w| !w[1].rapid && w[1].p[2] < w[0].p[2] && (w[1].p[0] - w[0].p[0]).abs() < 1e-9)
            .map(|w| (w[1].p[0], w[1].p[2]))
            .collect()
    };
    // The holes nearest first, from home.
    assert_eq!(plunges(&out[0]), [(145.0, -6.0), (395.0, -6.0), (645.0, -6.0)]);
    // The drill ended at the far part: the mill starts there and comes back, part by part,
    // each pocket's two passes then its outline.
    assert_eq!(
        plunges(&out[1]),
        [
            (610.0, -2.0),
            (610.0, -4.0),
            (600.0, -6.0),
            (360.0, -2.0),
            (360.0, -4.0),
            (350.0, -6.0),
            (110.0, -2.0),
            (110.0, -4.0),
            (100.0, -6.0)
        ]
    );
    // Every cutting move is still there (going from a pass down to the next adds a short one).
    let cutting = |l: &[crate::ui::app::Toolpath]| l.iter().map(|t| t.moves.iter().filter(|m| !m.rapid).count()).sum::<usize>();
    assert!(cutting(&out) >= cutting(&chosen));
}

#[test]
fn the_route_between_parts_is_short() {
    // Places on a ring, given in a muddled order: the route found goes round, not back and forth.
    let n = 24;
    let spots: Vec<[f64; 2]> = (0..n)
        .map(|k| {
            let a = (k * 7 % n) as f64 / n as f64 * std::f64::consts::TAU;
            [100.0 + 50.0 * a.cos(), 100.0 + 50.0 * a.sin()]
        })
        .collect();
    let order = crate::ui::toolpaths::tpgroups::route(&spots, &spots, [150.0, 100.0]);
    let mut seen = order.clone();
    seen.sort_unstable();
    assert_eq!(seen, (0..n).collect::<Vec<_>>());
    let length: f64 = std::iter::once([150.0, 100.0])
        .chain(order.iter().map(|k| spots[*k]))
        .collect::<Vec<_>>()
        .windows(2)
        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
        .sum();
    let ring = 2.0 * std::f64::consts::PI * 50.0;
    assert!(length < ring * 1.02, "{length} vs once round {ring}");
}

/// The person's request: toolpaths with different tools can't be grouped.
#[test]
fn only_toolpaths_with_the_same_tool_make_a_group() {
    let mut h = job_with_square([1.0, 1.0]);
    two_parts_in_two_toolpaths(&mut h);
    // A third toolpath with another cutter.
    let mut other = h.state().doc.toolpaths[0].clone();
    other.op.name = "V-carve".into();
    other.op.tool.dia *= 2.0;
    other.op.tool.name = "Wide bit".into();
    h.state_mut().doc.toolpaths.push(other);
    h.state_mut().persona = crate::ui::app::Persona::Machining;
    h.state_mut().right_open = true;
    h.state_mut().right = RightMode::List;
    h.run();
    // The visible toolpaths use two tools: the group button is off, and grouping says why.
    assert!(!h.state().visible_share_a_tool());
    h.state_mut().group_visible_toolpaths();
    assert!(h.state().doc.toolpaths.iter().all(|t| t.group.is_none()));
    assert!(h.state().message.as_deref().is_some_and(|m| m.contains("Wide bit")));
    h.state_mut().message = None;
    // With the other one hidden they group.
    h.state_mut().doc.toolpaths[2].visible = false;
    h.state_mut().group_visible_toolpaths();
    let g = h.state().doc.toolpaths[0].group.clone().expect("grouped");
    // The other tool's toolpath can't go in: not from its menu, not dropped on the group, not
    // dropped among its toolpaths.
    let other = h.state().doc.toolpaths.iter().position(|t| t.op.name == "V-carve").unwrap();
    assert!(!h.state().fits_group(other, &g));
    h.state_mut().put_in_group(other, Some(g.clone()));
    h.state_mut().drop_toolpath(other, crate::ui::toolpaths::tpgroups::TpDrop::Group(g.clone()));
    h.state_mut().drop_toolpath(other, crate::ui::toolpaths::tpgroups::TpDrop::Row { target: 0, after: true });
    let other = h.state().doc.toolpaths.iter().position(|t| t.op.name == "V-carve").unwrap();
    assert!(h.state().doc.toolpaths[other].group.is_none());
    assert!(h.state().status.contains("same tool only"), "{}", h.state().status);
    // Its own group, then renamed as the first group: refused too.
    h.state_mut().put_in_group(other, None);
    let own = h.state().doc.toolpaths.iter().find(|t| t.op.name == "V-carve").unwrap().group.clone().unwrap();
    h.state_mut().rename_toolpath_group(&own, &g);
    assert_eq!(h.state().doc.toolpaths.iter().find(|t| t.op.name == "V-carve").unwrap().group.as_deref(), Some(own.as_str()));
    // A toolpath with the same tool still goes in.
    let mut same = h.state().doc.toolpaths[0].clone();
    same.op.name = "Drill".into();
    same.group = None;
    h.state_mut().doc.toolpaths.push(same);
    let k = h.state().doc.toolpaths.len() - 1;
    h.state_mut().put_in_group(k, Some(g.clone()));
    assert!(h.state().doc.toolpaths.iter().find(|t| t.op.name == "Drill").unwrap().group == Some(g));
}

/// The person's request: allowances are made explicit. The form says what an allowance does to
/// the part, the list shows it beside the toolpath, and the job sheet gives it.
#[test]
fn allowances_are_spelled_out() {
    use crate::ui::{allowance_says, AllowanceOn};
    assert_eq!(allowance_says(0.0, AllowanceOn::Part, "mm"), "No allowance: cut to the size drawn.");
    assert_eq!(
        allowance_says(0.5, AllowanceOn::Part, "mm"),
        "0.5 mm left on the wall: the part comes out 1.0 mm bigger across, for a finishing pass."
    );
    assert_eq!(
        allowance_says(-0.1, AllowanceOn::Hole, "mm"),
        "0.1 mm past the line: the hole comes out 0.2 mm bigger across (for an easy fit)."
    );
    assert!(allowance_says(0.3, AllowanceOn::Pocket, "mm").contains("pocket comes out 0.6 mm smaller"));
    let mut h = job_with_square([1.0, 1.0]);
    two_parts_in_two_toolpaths(&mut h);
    let unit = h.state().doc.job.unit();
    h.state_mut().doc.toolpaths[1].op.allowance = 0.25;
    h.state_mut().persona = crate::ui::app::Persona::Machining;
    h.state_mut().right_open = true;
    h.state_mut().right = RightMode::List;
    h.run();
    // Beside the toolpath in the list.
    h.get_by_label(&format!("+0.25 {unit}"));
    // In the job sheet.
    let sheet = h.state().job_sheet_html("job");
    assert!(sheet.contains(&format!("+0.25 {unit}")) && sheet.contains("left on the wall"), "{sheet}");
    // In the form, with what it does.
    h.state_mut().selected_tp = Some(1);
    h.state_mut().edit_toolpath();
    h.run();
    assert!(h.get_all_by_label_contains("left on the wall").next().is_some());
}

/// No-go zones, as the person asked: fast moves in the machine file go round a clamp between the
/// start and the part; a zone over the cut is pointed out before saving.
#[test]
fn fast_moves_go_round_no_go_zones_and_cuts_inside_are_pointed_out() {
    let mut h = square_with_profile();
    let plain = h.state().gcode_text(None).unwrap();
    let start = h.state().doc.toolpaths[0].moves.iter().find(|m| !m.rapid).map(|m| m.p).unwrap();
    let home = h.state().doc.machine_on_job().home;
    // A small clamp halfway along the straight way from home to the start of the cut.
    let mid = [(home[0] + start[0]) / 2.0, (home[1] + start[1]) / 2.0];
    let clamp = crate::geom::Path::closed(crate::geom::rect(mid, 0.3, 0.3, 0.0));
    h.state_mut().doc.no_go = vec![clamp.clone()];
    let round = h.state().gcode_text(None).unwrap();
    assert!(round.lines().count() > plain.lines().count(), "the fast move went round");
    // No fast move in the file passes over the clamp.
    let dia = h.state().doc.toolpaths[0].op.tool.dia;
    let mut at = [home[0], home[1]];
    for line in round.lines() {
        let word = |c: char| line.split_whitespace().find_map(|w| w.strip_prefix(c).and_then(|v| v.parse::<f64>().ok()));
        let next = [word('X').unwrap_or(at[0]), word('Y').unwrap_or(at[1])];
        if line.starts_with("G0") {
            for k in 0..=20 {
                let t = k as f64 / 20.0;
                let p = [at[0] + (next[0] - at[0]) * t, at[1] + (next[1] - at[1]) * t];
                let away = ((p[0] - mid[0]).abs() - 0.15).max(0.0).hypot(((p[1] - mid[1]).abs() - 0.15).max(0.0));
                assert!(away > dia / 2.0 - 0.01, "{line}: {p:?} is {away} from the clamp");
            }
        }
        at = next;
    }
    // The time follows the longer way.
    let t = h.state().doc.toolpaths[0].clone();
    let rapid = crate::cam::toolpath::RAPID_RATE_MM;
    let with_zone = h.state().toolpath_seconds(&t, rapid);
    h.state_mut().doc.no_go.clear();
    assert!(with_zone >= h.state().toolpath_seconds(&t, rapid));
    // A zone over the cut itself: pointed out before cutting.
    h.state_mut().doc.no_go = vec![crate::geom::Path::closed(crate::geom::rect(start[..2].try_into().unwrap(), 0.2, 0.2, 0.0))];
    let found = crate::ui::toolpaths::checks::check_all(h.state(), None);
    assert!(
        found.iter().any(|f| f.level == crate::ui::toolpaths::checks::Level::Danger && f.text.contains("no-go zone")),
        "{:?}",
        found.iter().map(|f| &f.text).collect::<Vec<_>>()
    );
    // The window opens from the Toolpaths menu and takes selected closed shapes.
    h.state_mut().no_go_open = true;
    h.state_mut().doc.no_go.clear();
    h.run();
    click(&mut h, "Use the selected closed shapes");
    assert_eq!(h.state().doc.no_go.len(), 1, "the square selected");
}

/// A V-carve inlay, as the person asked: the pocket on this sheet with its flat bottom, and the
/// plug, turned over in a frame, on a new sheet, started lower by the glue gap.
#[test]
fn a_vcarve_inlay_makes_the_pocket_and_the_plug() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().open_inlay();
    h.run();
    h.get_by_label("Make the pocket and the plug");
    let mut form = h.state().tp_tools.inlay.clone().unwrap();
    (form.pocket_depth, form.gap, form.margin) = (0.2, 0.1, 0.4);
    h.state_mut().make_inlay(&form).unwrap();
    let t = &h.state().doc.toolpaths;
    assert_eq!(t.len(), 2);
    let (pocket, plug) = (&t[0], &t[1]);
    assert!(pocket.op.name.contains("pocket") && plug.op.name.contains("plug"));
    assert_eq!((pocket.sheet, plug.sheet), (0, 1), "the plug on a sheet of its own");
    let lowest = |t: &crate::ui::app::Toolpath| t.moves.iter().filter(|m| !m.rapid).map(|m| m.p[2]).fold(0.0, f64::min);
    assert!((lowest(pocket) + 0.2).abs() < 1e-6, "{}", lowest(pocket));
    assert!((lowest(plug) + 0.3).abs() < 1e-6, "the gap then the pocket's depth: {}", lowest(plug));
    // The plug's frame and turned-over square are on the new sheet; the plug cuts round the square.
    let on_new: Vec<&crate::ui::app::Vector> = h.state().doc.vectors.iter().filter(|v| v.sheet == 1).collect();
    assert_eq!(on_new.len(), 2);
    assert!(
        plug.moves.iter().filter(|m| !m.rapid && m.p[2] < -0.1).all(|m| (m.p[0] - 5.0).abs() >= 0.95 || (m.p[1] - 5.0).abs() >= 0.95),
        "nothing taken from the plug itself"
    );
    // Without a selection it says why.
    h.state_mut().selected.clear();
    assert!(h.state_mut().make_inlay(&form).unwrap_err().contains("Select"));
}

/// In a two-sided job, a toolpath moves to the other face from its right-click menu.
#[test]
fn a_toolpath_moves_to_the_other_face() {
    let mut h = square_with_profile();
    h.state_mut().move_toolpath_to_other_face(0);
    assert_eq!(h.state().doc.toolpaths[0].face, 0, "only in a two-sided job");
    h.state_mut().doc.job.two_sided = true;
    h.state_mut().move_toolpath_to_other_face(0);
    assert_eq!(h.state().doc.toolpaths[0].face, 1);
    assert!(!h.state().doc.toolpath_on_side(&h.state().doc.toolpaths[0]), "no longer on the face shown");
    h.state_mut().do_undo();
    assert_eq!(h.state().doc.toolpaths[0].face, 0);
}
