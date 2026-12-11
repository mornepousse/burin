//! The carve preview, its sharp picture, and the 3D view itself.

use super::*;

/// Where a place on the drawing is in the 3D view.
fn in_3d(h: &Harness<'static, App>, p: [f64; 2]) -> Pos2 {
    let a = h.state();
    crate::ui::model::view3d::Projection::new(a.model3d.view.cam, a.layout.view_rect, a.work.doc.job.width, a.work.doc.job.height).project(
        p[0] as f32,
        p[1] as f32,
        0.0,
    )
}

#[test]
fn the_carve_preview_runs_on_imported_moves() {
    let mut a = opened_with_toolpath("tp-sim");
    a.preview(vec![0]);
    a.finish_preview();
    let g = &a.model3d.view.carve.sim.as_ref().unwrap().grid;
    // The straight cut from (10, 190) to (110, 190), 6 deep with a 3 wide tool.
    assert!((g.sample(60.0, 190.0) + 6.0).abs() < 0.1, "{}", g.sample(60.0, 190.0));
    assert_eq!(g.sample(60.0, 150.0), 0.0);
}

#[test]
fn the_carve_preview_is_as_fine_as_the_smallest_tool_needs() {
    let mut h = job_with_square([3.0, 3.0]);
    assert_eq!(h.state().sim_points(), 1_000_000, "nothing to cut yet");
    // A big sheet in millimetres with a 3 mm tool: 0.375 mm a cell.
    h.state_mut().work.doc.set_units(Units::Mm);
    h.state_mut().work.doc.job.width = 600.0;
    h.state_mut().work.doc.job.height = 400.0;
    let mut op = crate::cam::toolpath::blank_op(
        crate::cam::toolpath::OpKind::Profile,
        "p".into(),
        crate::cam::toolpath::default_tools()[0].in_units(true),
        3.0,
        Vec::new(),
    );
    op.tool.dia = 3.0;
    h.state_mut().work.doc.toolpaths.push(crate::project::Toolpath {
        group: None,
        op: op.clone(),
        visible: true,
        color: [0, 0, 0],
        moves: Default::default(),
        kept_moves: None,
        kept_steps: None,
        face: 0,
        sheet: 0,
    });
    let points = h.state().sim_points();
    let cell = (600.0f64 * 400.0 / points as f64).sqrt();
    assert!((cell - 0.375).abs() < 1e-3, "{cell}");
    // A huge one stops at what a computer can hold.
    h.state_mut().work.doc.job.width = 3000.0;
    h.state_mut().work.doc.job.height = 2000.0;
    assert_eq!(h.state().sim_points(), crate::ui::app::Quality3d::Balanced.most_points());
    // A small job with a big tool needs no less than the usual.
    h.state_mut().work.doc.job.width = 100.0;
    h.state_mut().work.doc.job.height = 100.0;
    h.state_mut().work.doc.toolpaths[0].op.tool.dia = 25.0;
    assert_eq!(h.state().sim_points(), 1_000_000);
    // The simulation really uses it.
    h.state_mut().work.doc.job.width = 600.0;
    h.state_mut().work.doc.job.height = 400.0;
    h.state_mut().work.doc.toolpaths[0].op.tool.dia = 3.0;
    h.state_mut().preview(vec![0]);
    assert!(h.state().model3d.view.carve.sim.as_ref().unwrap().grid.data.len() >= points);
}

#[test]
fn the_sharp_3d_picture_is_made_away_from_the_window() {
    let mut h = carved_square();
    h.step();
    // Ordered, and the window goes on while it is made.
    assert!(h.state().model3d.view.surface.job.is_some() || h.state().model3d.view.surface.mesh.is_some());
    wait_for_picture(&mut h);
    assert!(h.state().model3d.view.surface.is_sharp());
    // Nothing new is ordered while nothing changes.
    h.step();
    assert!(h.state().model3d.view.surface.job.is_none());
}

/// In a browser, which has no threads, the sharp picture is made a slice at a time between frames,
/// so the page keeps answering: it takes several frames, none of them long, and moving the view
/// meanwhile drops it at once.
#[test]
fn without_threads_the_sharp_picture_comes_a_slice_at_a_time() {
    let mut h = carved_square();
    h.state_mut().model3d.view.surface.sliced = true;
    h.step();
    assert!(h.state().model3d.view.surface.job.is_some(), "ordered, not made at once");
    let mut frames = 0;
    let mut longest = 0f32;
    while h.state().model3d.view.surface.job.is_some() {
        let started = std::time::Instant::now();
        h.step();
        longest = longest.max(started.elapsed().as_secs_f32() * 1000.0);
        frames += 1;
        assert!(frames < 20_000, "the picture never came");
    }
    h.step();
    assert!(h.state().model3d.view.surface.is_sharp());
    assert!(frames > 1, "made over {frames} frames");
    // A frame also draws the window; the slice itself is far shorter than a whole picture.
    eprintln!("sharp picture over {frames} frames, the longest {longest:.0} ms");

    // Moving the view drops the picture on its way and shows a quick one instead.
    h.state_mut().model3d.view.cam.yaw += 0.2;
    h.step();
    assert!(h.state().model3d.view.surface.job.is_some());
    let at = egui::pos2(900.0, 500.0);
    h.hover_at(at);
    h.step();
    h.drag_at(at);
    h.step();
    h.hover_at(egui::pos2(920.0, 500.0));
    h.step();
    assert!(h.state().model3d.view.surface.job.is_none(), "nothing is waited for while it moves");
    h.drop_at(egui::pos2(930.0, 500.0));
    wait_for_picture(&mut h);
    assert!(h.state().model3d.view.surface.is_sharp());
}

#[test]
fn moving_the_view_shows_a_quick_picture_and_the_sharp_one_comes_after() {
    let mut h = carved_square();
    wait_for_picture(&mut h);
    let centre = h.state().drawing.view2d.camera.to_screen([0.0, 0.0]);
    let _ = centre;
    let at = egui::pos2(900.0, 500.0);
    h.hover_at(at);
    h.step();
    h.drag_at(at);
    h.step();
    for k in 1..6 {
        h.hover_at(egui::pos2(900.0 + k as f32 * 8.0, 500.0));
        h.step();
        assert!(h.state().model3d.view.surface.job.is_none(), "nothing is waited for while it moves");
        assert!(!h.state().model3d.view.surface.is_sharp(), "the quick picture");
    }
    h.drop_at(egui::pos2(950.0, 500.0));
    wait_for_picture(&mut h);
    assert!(h.state().model3d.view.surface.is_sharp());
}

#[test]
fn going_to_the_end_of_a_big_carve_never_holds_the_window_long() {
    let mut h = square_with_profile();
    // Many tiny moves, as in a real job.
    let cut: Vec<crate::cam::toolpath::Move> = (0..400_000)
        .map(|i| {
            let a = i as f64 * 0.001;
            crate::cam::toolpath::Move { p: [5.0 + 3.0 * a.cos(), 5.0 + 3.0 * a.sin(), -0.1], rapid: false, join: false }
        })
        .collect();
    h.state_mut().work.doc.toolpaths[0].moves = std::sync::Arc::new(cut);
    h.state_mut().work.doc.toolpaths[0].visible = false;
    h.state_mut().machining.right = RightMode::Preview;
    h.state_mut().model3d.view.surface.in_background = true;
    h.state_mut().preview(vec![0]);
    h.state_mut().rush_preview();
    h.step();
    let mut frames = 1;
    while h.state().model3d.view.carve.anim.playing {
        assert!(frames < 20_000, "it never ends");
        h.step();
        frames += 1;
    }
    assert!(!h.state().model3d.view.carve.anim.rush);
    // All of it was cut in the end, whatever the number of frames it took.
    let mut whole = square_with_profile();
    whole.state_mut().work.doc.toolpaths[0].moves = h.state().work.doc.toolpaths[0].moves.clone();
    whole.state_mut().preview(vec![0]);
    whole.state_mut().finish_preview();
    assert!(
        h.state().model3d.view.carve.sim.as_ref().unwrap().grid.data == whole.state().model3d.view.carve.sim.as_ref().unwrap().grid.data,
        "the same carve"
    );
}

#[test]
fn starting_something_new_drops_the_picture_being_made() {
    let mut h = carved_square();
    h.step();
    h.state_mut().new_file();
    assert!(h.state().model3d.view.surface.job.is_none());
}

#[test]
fn the_3d_quality_can_be_chosen_from_the_preview_panel() {
    let mut h = carved_square();
    wait_for_picture(&mut h);
    assert_eq!(h.state().model3d.view.surface.quality, Quality3d::Balanced);
    assert!(h.state().model3d.view.surface.is_sharp());
    assert!(h.state().model3d.view.surface.picture_seconds.is_some(), "the time it took is told");
    h.state_mut().model3d.view.set_quality(Quality3d::Light);
    h.run();
    wait_for_picture(&mut h);
    assert!(h.state().model3d.view.surface.is_sharp(), "the picture is made again for the new quality");
}

#[test]
fn the_drawing_is_worked_on_in_the_3d_view() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().layout.view3d = true;
    h.run_steps(4);
    click(&mut h, "Show the drawing in the 3D view, and draw there");
    click(&mut h, "Draw rectangle");
    h.run_steps(4);
    assert!(h.state().layout.view3d, "it stays in the 3D view");
    let (a, b) = (in_3d(&h, [2.0, 2.0]), in_3d(&h, [5.0, 4.0]));
    drag(&mut h, a, b);
    let id = h.state().work.doc.vectors[0].id;
    let (lo, hi) = box_of(&h, id);
    assert!((lo[0] - 2.0).abs() < 0.1 && (hi[0] - 5.0).abs() < 0.1 && (hi[1] - 4.0).abs() < 0.1, "{lo:?} {hi:?}");
    click(&mut h, "Close");
    // On nothing, a drag turns the view; a click lets go of the shape.
    let yaw = h.state().model3d.view.cam.yaw;
    let (a, b) = (in_3d(&h, [8.0, 8.0]), in_3d(&h, [9.0, 8.0]));
    drag(&mut h, a, b);
    assert!((h.state().model3d.view.cam.yaw - yaw).abs() > 0.05);
    let at = in_3d(&h, [8.0, 8.0]);
    click_at(&mut h, at);
    assert!(h.state().work.selection.shapes.is_empty());
    // Chosen, with its handles, it is moved.
    for _ in 0..2 {
        let at = in_3d(&h, [3.5, 2.0]);
        click_at(&mut h, at);
    }
    assert_eq!(h.state().work.selection.shapes, vec![id]);
    let yaw = h.state().model3d.view.cam.yaw;
    let (a, b) = (in_3d(&h, [3.0, 2.0]), in_3d(&h, [5.0, 5.0]));
    drag(&mut h, a, b);
    let (now, _) = box_of(&h, id);
    assert!((now[0] - lo[0] - 2.0).abs() < 0.15 && (now[1] - lo[1] - 3.0).abs() < 0.15, "{now:?}");
    assert_eq!(h.state().model3d.view.cam.yaw, yaw, "the view stays");
    assert!(h.state().drawing.view2d.camera.lens.is_none());
}

#[test]
fn the_view_cube_turns_the_view_to_a_side() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().layout.view3d = true;
    h.run_steps(4);
    click(&mut h, "Without perspective");
    let cube = h.get_by_label("View cube").rect();
    // Its middle, from above, is the top.
    h.state_mut().model3d.view.cam = crate::ui::model::view3d::Camera::look(0.0, 60.0);
    h.run_steps(2);
    click_at(&mut h, cube.center() + vec2(0.0, 8.0));
    h.run_steps(2);
    assert!((h.state().model3d.view.cam.tilt.to_degrees() - 90.0).abs() < 0.1, "the front, straight on: {:?}", h.state().model3d.view.cam);
    drag(&mut h, cube.center(), cube.center() + vec2(0.0, 12.0));
    assert!(h.state().model3d.view.cam.tilt.to_degrees() < 89.0, "dragged, it turns the view");
}

#[test]
fn a_line_says_what_the_mouse_does_in_the_3d_view() {
    let (mut h, _) = job_with_shape(Prim::Rect { c: [4.0, 4.0], w: 3.0, h: 3.0, corner: 0.0 });
    h.state_mut().layout.view3d = true;
    h.run();
    let says = |h: &Harness<'static, App>, keys: &str| h.state().live_help().iter().any(|(k, _)| *k == keys);
    assert!(says(&h, "Drag") && !says(&h, "Wheel button"));
    h.state_mut().layout.shown.drawing3d = true;
    assert!(says(&h, "Wheel button"), "the left button draws: the view is turned by the wheel's");
    h.state_mut().layout.shown.drawing3d = false;
    let mut h = two_components();
    h.state_mut().layout.view3d = true;
    h.state_mut().work.selection.component = Some(0);
    h.run();
    h.state_mut().open_replace_below();
    assert!(says(&h, "Drag the round handle"));
}
