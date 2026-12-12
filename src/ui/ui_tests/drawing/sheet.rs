//! The job's set-up from the drawing side, and how the sheet is painted.

use super::*;

#[test]
fn material_setup_cancel_restores_values() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().machining.right_open = true;
    h.run();
    click(&mut h, "Set ...");
    assert!(matches!(h.state().machining.right, RightMode::Material(_)));
    h.state_mut().work.doc.job.set_thickness(2.0);
    h.run();
    click(&mut h, "Cancel");
    assert_eq!(h.state().work.doc.job.thickness(), 0.5);
}

#[test]
fn the_job_can_be_changed_from_the_drawing_tab_and_undone() {
    let mut h = job_with_square([5.0, 5.0]);
    let steps = h.state().work.undo.len();
    click(&mut h, "Stock & origin...");
    assert!(matches!(h.state().drawing.in_hand.form, LeftForm::Job { first: false, .. }));
    h.state_mut().work.doc.job.set_width(20.0);
    h.run();
    click(&mut h, "Datum Centre");
    assert_eq!(h.state().work.doc.job.datum, Datum::Centre);
    click(&mut h, "OK");
    assert!(matches!(h.state().drawing.in_hand.form, LeftForm::None));
    assert_eq!(h.state().work.undo.len(), steps + 1, "one step of undo");
    assert_eq!(h.state().work.doc.job.origin(), [10.0, 5.0]);
    h.state_mut().do_undo();
    assert_eq!(h.state().work.doc.job.width(), 10.0);
    assert_eq!(h.state().work.doc.job.datum, Datum::BottomLeft);
    h.state_mut().do_redo();
    assert_eq!(h.state().work.doc.job.width(), 20.0);
}

#[test]
fn job_setup_opens_even_if_the_left_panel_was_hidden() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().layout.left_open = false;
    h.run();
    h.state_mut().open_job_setup();
    h.run();
    assert!(h.state().layout.left_open);
    h.get_by_label("OK");
}

#[test]
fn shrinking_the_job_says_when_shapes_end_up_outside() {
    let mut h = job_with_square([8.0, 8.0]);
    h.state_mut().open_job_setup();
    h.state_mut().work.doc.job.set_width(4.0);
    h.run();
    click(&mut h, "OK");
    assert!(h.state().work.notices.status.contains("outside the job"), "{}", h.state().work.notices.status);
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
fn each_kind_of_move_is_told_apart_for_drawing() {
    let at = [1.0, 1.0, 5.0];
    assert_eq!(move_kind(at, &Move { p: [1.0, 1.0, -2.0], rapid: false, join: false }), MoveKind::Plunge);
    assert_eq!(move_kind([1.0, 1.0, -2.0], &Move { p: [1.0, 1.0, 5.0], rapid: true, join: false }), MoveKind::Retract);
    assert_eq!(move_kind(at, &Move { p: [4.0, 1.0, 5.0], rapid: true, join: false }), MoveKind::Rapid);
    assert_eq!(move_kind(at, &Move { p: [1.0, 1.0, 2.0], rapid: true, join: false }), MoveKind::Rapid, "fast and down is a fast move");
    assert_eq!(move_kind(at, &Move { p: [4.0, 1.0, -2.0], rapid: false, join: false }), MoveKind::Cut, "a ramp cuts");
}

#[test]
fn another_job_opened_in_the_same_window_is_fitted_to_it() {
    let mut h = harness();
    h.state_mut().new_file();
    h.state_mut().drawing.in_hand.form = LeftForm::None;
    h.run();
    let small = h.state().drawing.view2d.camera.scale;
    // A job ten times as wide, as another project opened over this one.
    let mut doc = h.state().work.doc.clone();
    doc.job.set_width(doc.job.width() * 10.0);
    doc.job.set_height(doc.job.height() * 10.0);
    h.state_mut().work.doc = doc;
    h.state_mut().reset_state();
    h.state_mut().layout.screen = Screen::Work;
    h.run();
    let big = h.state().drawing.view2d.camera.scale;
    assert!(big < small * 0.2, "zoomed out to the new job: {small} then {big}");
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
        h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle(c, 0.04))], Prim::Free);
    }
    let time = |h: &mut Harness<'static, App>, what: &str| {
        for _ in 0..3 {
            h.step();
        }
        let start = std::time::Instant::now();
        for k in 0..20 {
            let at = h.state().drawing.view2d.camera.to_screen([3.0 + k as f64 * 0.1, 5.0]);
            h.hover_at(at);
            h.step();
        }
        println!("{what}: {:.1} ms a frame", start.elapsed().as_secs_f64() * 1000.0 / 20.0);
    };
    time(&mut h, "5000 shapes");
    h.state_mut().work.select_all();
    time(&mut h, "all chosen");
    if std::env::var_os("BURIN_CHOSEN_ONLY").is_some() {
        return;
    }
    h.state_mut().work.selection.shapes.clear();
    h.state_mut().start_draw(crate::project::DrawKind::Polyline);
    time(&mut h, "drawing a line");
    h.state_mut().drawing.in_hand.form = LeftForm::None;
    h.state_mut().drawing.in_hand.tool = crate::ui::app::Tool2::Nodes;
    time(&mut h, "node tool");
    h.state_mut().drawing.in_hand.tool = crate::ui::app::Tool2::Select;
    h.state_mut().drawing.view2d.camera.auto_fit = false;
    h.state_mut().drawing.view2d.camera.scale *= 8.0;
    time(&mut h, "zoomed in");
    h.state_mut().drawing.view2d.camera.auto_fit = true;
    h.state_mut().work.select_all();
    h.state_mut().start_op(crate::cam::toolpath::OpKind::Pocket);
    time(&mut h, "toolpath form");
    // Its toolpath for a few of them.
    h.state_mut().work.selection.shapes.truncate(100);
    if let RightMode::Op { op, .. } = &mut h.state_mut().machining.right {
        op.tool.dia = 0.05;
        op.stepover = 0.02;
    }
    h.state_mut().calculate_op();
    h.state_mut().work.selection.shapes.clear();
    h.state_mut().layout.view3d = false;
    time(&mut h, "its toolpath shown");
    h.state_mut().layout.view3d = true;
    time(&mut h, "3D view");
}
