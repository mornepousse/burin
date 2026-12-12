//! Warnings when a toolpath goes deeper than the material or the board under it.

use super::*;

#[test]
fn a_cut_through_the_material_asks_first() {
    let mut h = job_with_square([5.0, 5.0]);
    let thick = h.state().work.doc.job.thickness;
    profile_on(&mut h, thick + 0.1);
    click(&mut h, "Calculate");
    assert!(h.state().machining.tp_list.through_warning.is_some());
    assert!(h.state().work.doc.toolpaths.is_empty(), "nothing calculated yet");
    h.get_by_label_contains("Material thickness");
    click(&mut h, "Cancel");
    assert!(h.state().machining.tp_list.through_warning.is_none());
    assert!(h.state().work.doc.toolpaths.is_empty(), "cancelled");
    assert!(matches!(h.state().machining.right, RightMode::Op { .. }), "back to the form to change the depth");
    click(&mut h, "Calculate");
    click(&mut h, "Calculate Anyway");
    assert_eq!(h.state().work.doc.toolpaths.len(), 1);
}

#[test]
fn a_cut_to_exactly_the_thickness_does_not_ask() {
    let mut h = job_with_square([5.0, 5.0]);
    let thick = h.state().work.doc.job.thickness;
    profile_on(&mut h, thick);
    click(&mut h, "Calculate");
    assert!(h.state().machining.tp_list.through_warning.is_none());
    assert_eq!(h.state().work.doc.toolpaths.len(), 1);
}

#[test]
fn the_preview_warns_of_toolpaths_now_deeper_than_the_material() {
    let mut h = job_with_square([5.0, 5.0]);
    let thick = h.state().work.doc.job.thickness;
    profile_on(&mut h, thick);
    click(&mut h, "Calculate");
    assert!(h.state().work.notices.message.is_none());
    h.state_mut().preview(vec![0]);
    assert!(h.state().work.notices.message.is_none(), "still fits");
    h.state_mut().work.doc.job.thickness = thick / 2.0;
    h.state_mut().preview(vec![0]);
    let name = h.state().work.doc.toolpaths[0].op.name.clone();
    let told = h.state().work.notices.message.clone().expect("a warning");
    assert!(told.contains("cut through") && told.contains(&name), "{told}");
}

#[test]
fn recalculating_warns_of_every_toolpath_past_the_material() {
    let mut h = deep_profile();
    click(&mut h, "Recalculate all toolpaths");
    let told = h.state().work.notices.message.clone().expect("a warning");
    assert!(told.contains("cut through") && told.contains("Profile 1") && told.contains("0.53") && told.contains("0.5 "), "{told}");
    assert!(told.contains("sacrificial"), "it may well be meant: {told}");
    // It only warns: the toolpath is still there, and is cleared with OK.
    assert_eq!(h.state().work.doc.toolpaths.len(), 1);
    h.get_all_by_label("OK").last().unwrap().click();
    h.run();
    assert!(h.state().work.notices.message.is_none());
}

#[test]
fn recalculating_after_a_shape_changed_warns_too_but_not_within_the_material() {
    let mut h = deep_profile();
    for q in h.state_mut().work.doc.vectors[0].paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
        q[0] += 1.0;
    }
    h.run();
    h.state_mut().recalculate_all();
    h.run();
    assert!(h.state().work.notices.message.as_deref().unwrap_or("").contains("Profile 1"), "{:?}", h.state().work.notices.message);
    // Within the material nothing is said.
    let mut h = square_with_profile();
    click(&mut h, "Recalculate all toolpaths");
    assert!(h.state().work.notices.message.is_none());
    for q in h.state_mut().work.doc.vectors[0].paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
        q[0] += 1.0;
    }
    h.run();
    assert!(h.state().work.notices.message.is_none());
}

#[test]
fn only_the_toolpaths_that_went_too_deep_and_were_redone_are_named() {
    let mut h = deep_profile();
    h.state_mut().work.doc.toolpaths[0].op.name = "Traverse".into();
    // A second toolpath within the material, on another shape.
    let other = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle([8.0, 8.0], 0.5))], Prim::Free);
    h.state_mut().work.selection.shapes = vec![other];
    h.state_mut().start_op(crate::cam::toolpath::OpKind::Profile);
    h.state_mut().calculate_op();
    h.state_mut().work.doc.toolpaths[1].op.name = "Dedans".into();
    h.state_mut().layout.view3d = false;
    h.state_mut().machining.right = RightMode::List;
    h.run();
    click(&mut h, "Recalculate all toolpaths");
    let told = h.state().work.notices.message.clone().unwrap();
    assert!(told.contains("Traverse") && !told.contains("Dedans"), "{told}");
    h.state_mut().work.notices.message = None;
    // Moving the other shape redoes only that one: it stays within the material, so nothing is said.
    for q in h.state_mut().work.doc.vectors[1].paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
        q[0] -= 1.0;
    }
    h.run();
    assert!(h.state().work.notices.message.is_none(), "{:?}", h.state().work.notices.message);
}

#[test]
fn a_recalculation_in_the_background_warns_when_it_ends() {
    let mut h = deep_profile();
    h.state_mut().machining.background_recalc = true;
    h.get_by_label("Recalculate all toolpaths").click();
    h.step();
    h.step();
    // On a quick computer it can be done already.
    assert!(h.state().machining.recalc.is_none() || h.state().work.notices.message.is_none(), "not before it's done");
    if h.state().machining.recalc.is_some() {
        wait_for_recalc(&mut h);
    }
    assert!(h.state().work.notices.message.as_deref().unwrap_or("").contains("Profile 1"));
}

#[test]
fn a_long_list_of_toolpaths_past_the_material_fits_the_warning() {
    let mut h = deep_profile();
    let one = h.state().work.doc.toolpaths[0].clone();
    for _ in 0..30 {
        h.state_mut().work.doc.toolpaths.push(one.clone());
    }
    h.state_mut().warn_if_too_deep(&(0..31).collect::<Vec<_>>());
    let told = h.state().work.notices.message.clone().unwrap();
    assert!(told.contains("and 19 more"), "{told}");
    assert!(told.lines().count() < 25);
}

#[test]
fn a_project_opening_is_not_a_warning_yet() {
    let mut h = deep_profile();
    let dir = std::env::temp_dir().join(format!("burin-open-deep-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("job.burin");
    h.state_mut().work.doc.toolpaths[0].moves = Default::default();
    std::fs::write(&file, serde_json::to_string(&h.state().work.doc).unwrap()).unwrap();
    let mut a = App::for_tests();
    a.open_path(file).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(a.work.notices.message.is_none());
    assert!(!a.work.doc.toolpaths[0].moves.is_empty(), "its moves are worked out again all the same");
    // The preview still tells.
    a.preview(vec![0]);
    assert!(a.work.notices.message.as_deref().unwrap_or("").contains("cut through"));
}

#[test]
fn a_toolpath_deeper_than_its_settings_say_warns_from_its_moves() {
    // Such as a V-carve, whose depth comes from the width of the shape.
    let mut h = square_with_profile();
    let thick = h.state().work.doc.job.thickness;
    h.state_mut().work.doc.toolpaths[0].op.kind = crate::cam::toolpath::OpKind::VCarve;
    h.state_mut().work.doc.toolpaths[0].op.flat_depth = 0.0;
    h.state_mut().work.doc.toolpaths[0].moves = std::sync::Arc::new(vec![
        crate::cam::toolpath::Move { p: [1.0, 1.0, 1.0], rapid: true, join: false },
        crate::cam::toolpath::Move { p: [1.0, 1.0, -thick - 0.2], rapid: false, join: false },
    ]);
    h.state_mut().warn_if_too_deep(&[0]);
    assert!(h.state().work.notices.message.as_deref().unwrap_or("").contains("cut through"), "{:?}", h.state().work.notices.message);
}

#[test]
fn a_v_carve_wider_than_the_material_is_deep_stays_within_it_and_warns_of_nothing() {
    // A V-carve goes as deep as the shape is wide, and no deeper than the bottom of the material:
    // 2 wide with this bit would go through it.
    let mut h = job_with_square([5.0, 5.0]);
    let thick = h.state().work.doc.job.thickness;
    h.state_mut().start_op(crate::cam::toolpath::OpKind::VCarve);
    let RightMode::Op { op, .. } = &h.state().machining.right else { panic!() };
    assert!(crate::cam::toolpath::deepest_cut_in(op, thick) <= thick, "its settings see no danger");
    h.state_mut().confirm_depth_then_calculate();
    assert!(h.state().machining.tp_list.through_warning.is_none());
    let tp = &h.state().work.doc.toolpaths[0];
    let deep = crate::cam::toolpath::deepest_move(&tp.moves);
    assert!((deep - thick).abs() < 1e-9, "down to the bottom of the material, {thick}, and no further: {deep}");
    assert!(crate::cam::toolpath::deepest_cut_in(&tp.op, thick) <= thick + 1e-9);
    assert!(!h.state().work.notices.message.as_deref().unwrap_or("").contains("cut through"), "{:?}", h.state().work.notices.message);
    // Looked over, it says the material held it back.
    let found = crate::project::toolpaths::check_toolpath(tp, &h.state().work.doc.job, &h.state().work.doc.machine_on_job());
    assert!(found.iter().any(|f| f.text.contains("not thick enough")), "{found:?}");
}

#[test]
fn cutting_into_the_sacrificial_board_brings_no_warning() {
    let mut h = job_on_board(3.0, 13.8);
    click(&mut h, "Calculate");
    assert!(h.state().machining.tp_list.through_warning.is_none());
    assert_eq!(h.state().work.doc.toolpaths.len(), 1, "calculated without asking");
    h.state_mut().layout.view3d = false;
    h.state_mut().machining.right = RightMode::List;
    h.run();
    click(&mut h, "Recalculate all toolpaths");
    assert!(h.state().work.notices.message.is_none(), "{:?}", h.state().work.notices.message);
    h.state_mut().preview(vec![0]);
    assert!(h.state().work.notices.message.is_none(), "{:?}", h.state().work.notices.message);
}

#[test]
fn right_down_to_the_bottom_of_the_board_is_still_fine() {
    let mut h = job_on_board(3.0, 16.0);
    click(&mut h, "Calculate");
    assert!(h.state().machining.tp_list.through_warning.is_none());
    assert_eq!(h.state().work.doc.toolpaths.len(), 1);
}

#[test]
fn going_past_the_board_warns_at_every_step() {
    let mut h = job_on_board(3.0, 16.5);
    click(&mut h, "Calculate");
    assert_eq!(h.state().machining.tp_list.through_warning, Some(16.5), "asks first");
    h.get_by_label_contains("Sacrificial board: 3.0 mm, 16.0 mm in all");
    click(&mut h, "Calculate Anyway");
    assert_eq!(h.state().work.doc.toolpaths.len(), 1);
    h.state_mut().layout.view3d = false;
    h.state_mut().machining.right = RightMode::List;
    h.run();
    click(&mut h, "Recalculate all toolpaths");
    let told = h.state().work.notices.message.clone().expect("a warning");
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
    assert_eq!(h.state().machining.tp_list.through_warning, Some(13.8));
    click(&mut h, "Calculate Anyway");
    h.state_mut().layout.view3d = false;
    h.state_mut().machining.right = RightMode::List;
    h.run();
    click(&mut h, "Recalculate all toolpaths");
    let told = h.state().work.notices.message.clone().expect("a warning");
    assert!(told.contains("through the material") && told.contains("job's settings"), "{told}");
}

#[test]
fn the_board_is_set_in_the_job_and_material_forms_and_converts_with_units() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    h.get_by_label_contains("Cutting into it brings no warning");
    click(&mut h, "OK");
    h.state_mut().work.doc.job.spoil_board = 0.125;
    h.state_mut().work.doc.set_units(Units::Mm);
    assert!((h.state().work.doc.job.spoil_board - 3.175).abs() < 1e-9);
    h.state_mut().machining.right_open = true;
    h.state_mut().machining.right = RightMode::Material(Box::new(h.state().work.doc.clone()));
    h.run();
    h.get_by_label_contains("Cutting into it brings no warning");
    // A project saved before there was such a thing opens with none.
    let text = serde_json::to_string(&h.state().work.doc).unwrap().replace("\"spoil_board\":3.175,", "");
    assert!(!text.contains("spoil_board"));
    let old: crate::project::Doc = serde_json::from_str(&text).unwrap();
    assert_eq!(old.job.spoil_board, 0.0);
}
