//! The 3D side: the carve preview, components and the model tools.

use super::*;

#[test]
fn modeling_tab_makes_a_shape_visible_in_3d() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle([5.0, 5.0], 2.0))], Prim::Free);
    h.state_mut().select_all();
    h.run();
    click(&mut h, "3D Model");
    click(&mut h, "Create shape from selection");
    click(&mut h, "Apply");
    assert_eq!(h.state().doc.components.len(), 1);
    assert!(h.state().view3d);
    h.run();
    assert!(h.state().model.is_some());
}

#[test]
fn a_relief_form_goes_from_picture_to_3d_shape() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let img = crate::ui::drawing::bitmap::Image { w: 4, h: 4, rgba: std::sync::Arc::new(vec![200; 64]) };
    h.state_mut().open_relief_picture("wood.png".into(), &img);
    h.run();
    h.get_by_label("Dark is high (lithophane)");
    click(&mut h, "Apply");
    assert_eq!(h.state().doc.components.len(), 1);
    assert!(h.state().view3d);
    assert!(matches!(h.state().left, LeftForm::None));
}

#[test]
fn closing_the_relief_form_adds_nothing() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let img = crate::ui::drawing::bitmap::Image { w: 4, h: 4, rgba: std::sync::Arc::new(vec![200; 64]) };
    h.state_mut().open_relief_picture("wood.png".into(), &img);
    h.run();
    click(&mut h, "Close");
    assert!(h.state().doc.components.is_empty());
    assert!(matches!(h.state().left, LeftForm::None));
}

#[test]
fn the_carve_preview_runs_on_imported_moves() {
    let mut a = opened_with_toolpath("tp-sim");
    a.preview(vec![0]);
    a.finish_preview();
    let g = &a.carve.sim.as_ref().unwrap().grid;
    // The straight cut from (10, 190) to (110, 190), 6 deep with a 3 wide tool.
    assert!((g.sample(60.0, 190.0) + 6.0).abs() < 0.1, "{}", g.sample(60.0, 190.0));
    assert_eq!(g.sample(60.0, 150.0), 0.0);
}

#[test]
fn the_carve_preview_is_as_fine_as_the_smallest_tool_needs() {
    let mut h = job_with_square([3.0, 3.0]);
    assert_eq!(h.state().sim_points(), 1_000_000, "nothing to cut yet");
    // A big sheet in millimetres with a 3 mm tool: 0.375 mm a cell.
    h.state_mut().doc.set_units(Units::Mm);
    h.state_mut().doc.job.width = 600.0;
    h.state_mut().doc.job.height = 400.0;
    let mut op = crate::cam::toolpath::blank_op(
        crate::cam::toolpath::OpKind::Profile,
        "p".into(),
        crate::cam::toolpath::default_tools()[0].in_units(true),
        3.0,
        Vec::new(),
    );
    op.tool.dia = 3.0;
    h.state_mut().doc.toolpaths.push(crate::ui::app::Toolpath {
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
    h.state_mut().doc.job.width = 3000.0;
    h.state_mut().doc.job.height = 2000.0;
    assert_eq!(h.state().sim_points(), crate::ui::app::Quality3d::Balanced.most_points());
    // A small job with a big tool needs no less than the usual.
    h.state_mut().doc.job.width = 100.0;
    h.state_mut().doc.job.height = 100.0;
    h.state_mut().doc.toolpaths[0].op.tool.dia = 25.0;
    assert_eq!(h.state().sim_points(), 1_000_000);
    // The simulation really uses it.
    h.state_mut().doc.job.width = 600.0;
    h.state_mut().doc.job.height = 400.0;
    h.state_mut().doc.toolpaths[0].op.tool.dia = 3.0;
    h.state_mut().preview(vec![0]);
    assert!(h.state().carve.sim.as_ref().unwrap().grid.data.len() >= points);
}

#[test]
fn the_sharp_3d_picture_is_made_away_from_the_window() {
    let mut h = carved_square();
    h.step();
    // Ordered, and the window goes on while it is made.
    assert!(h.state().surface.job.is_some() || h.state().surface.mesh.is_some());
    wait_for_picture(&mut h);
    assert!(h.state().mesh_is_sharp());
    // Nothing new is ordered while nothing changes.
    h.step();
    assert!(h.state().surface.job.is_none());
}

/// In a browser, which has no threads, the sharp picture is made a slice at a time between frames,
/// so the page keeps answering: it takes several frames, none of them long, and moving the view
/// meanwhile drops it at once.
#[test]
fn without_threads_the_sharp_picture_comes_a_slice_at_a_time() {
    let mut h = carved_square();
    h.state_mut().surface.sliced = true;
    h.step();
    assert!(h.state().surface.job.is_some(), "ordered, not made at once");
    let mut frames = 0;
    let mut longest = 0f32;
    while h.state().surface.job.is_some() {
        let started = std::time::Instant::now();
        h.step();
        longest = longest.max(started.elapsed().as_secs_f32() * 1000.0);
        frames += 1;
        assert!(frames < 20_000, "the picture never came");
    }
    h.step();
    assert!(h.state().mesh_is_sharp());
    assert!(frames > 1, "made over {frames} frames");
    // A frame also draws the window; the slice itself is far shorter than a whole picture.
    eprintln!("sharp picture over {frames} frames, the longest {longest:.0} ms");

    // Moving the view drops the picture on its way and shows a quick one instead.
    h.state_mut().cam.yaw += 0.2;
    h.step();
    assert!(h.state().surface.job.is_some());
    let at = egui::pos2(900.0, 500.0);
    h.hover_at(at);
    h.step();
    h.drag_at(at);
    h.step();
    h.hover_at(egui::pos2(920.0, 500.0));
    h.step();
    assert!(h.state().surface.job.is_none(), "nothing is waited for while it moves");
    h.drop_at(egui::pos2(930.0, 500.0));
    wait_for_picture(&mut h);
    assert!(h.state().mesh_is_sharp());
}

#[test]
fn moving_the_view_shows_a_quick_picture_and_the_sharp_one_comes_after() {
    let mut h = carved_square();
    wait_for_picture(&mut h);
    let centre = h.state().to_screen([0.0, 0.0]);
    let _ = centre;
    let at = egui::pos2(900.0, 500.0);
    h.hover_at(at);
    h.step();
    h.drag_at(at);
    h.step();
    for k in 1..6 {
        h.hover_at(egui::pos2(900.0 + k as f32 * 8.0, 500.0));
        h.step();
        assert!(h.state().surface.job.is_none(), "nothing is waited for while it moves");
        assert!(!h.state().mesh_is_sharp(), "the quick picture");
    }
    h.drop_at(egui::pos2(950.0, 500.0));
    wait_for_picture(&mut h);
    assert!(h.state().mesh_is_sharp());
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
    h.state_mut().doc.toolpaths[0].moves = std::sync::Arc::new(cut);
    h.state_mut().doc.toolpaths[0].visible = false;
    h.state_mut().right = RightMode::Preview;
    h.state_mut().surface.in_background = true;
    h.state_mut().preview(vec![0]);
    h.state_mut().rush_preview();
    h.step();
    let mut frames = 1;
    while h.state().carve.anim.playing {
        assert!(frames < 20_000, "it never ends");
        h.step();
        frames += 1;
    }
    assert!(!h.state().carve.anim.rush);
    // All of it was cut in the end, whatever the number of frames it took.
    let mut whole = square_with_profile();
    whole.state_mut().doc.toolpaths[0].moves = h.state().doc.toolpaths[0].moves.clone();
    whole.state_mut().preview(vec![0]);
    whole.state_mut().finish_preview();
    assert!(h.state().carve.sim.as_ref().unwrap().grid.data == whole.state().carve.sim.as_ref().unwrap().grid.data, "the same carve");
}

#[test]
fn starting_something_new_drops_the_picture_being_made() {
    let mut h = carved_square();
    h.step();
    h.state_mut().new_file();
    assert!(h.state().surface.job.is_none());
}

#[test]
fn the_3d_quality_can_be_chosen_from_the_preview_panel() {
    use crate::ui::app::Quality3d;
    let mut h = carved_square();
    wait_for_picture(&mut h);
    assert_eq!(h.state().surface.quality, Quality3d::Balanced);
    assert!(h.state().mesh_is_sharp());
    assert!(h.state().surface.picture_seconds.is_some(), "the time it took is told");
    h.state_mut().set_quality3d(Quality3d::Light);
    h.run();
    wait_for_picture(&mut h);
    assert!(h.state().mesh_is_sharp(), "the picture is made again for the new quality");
}

#[test]
fn the_model_tools_bake_outline_trim_and_scale_the_shapes() {
    let mut h = harness();
    h.state_mut().load_sample();
    h.run();
    let app = h.state_mut();
    let comps = app.doc.components.len();
    // A copy of what shows, the originals left as they are.
    app.component_from_visible_model();
    assert_eq!(app.doc.components.len(), comps + 1);
    assert!(app.doc.components.last().unwrap().surface.is_some());
    app.doc.components.last_mut().unwrap().visible = false;
    // The outline of the round shape, as a vector.
    app.selected_comp = Some(1);
    let vectors = app.doc.vectors.len();
    app.boundary_around_component();
    assert_eq!(app.doc.vectors.len(), vectors + 1);
    let outline = app.doc.vectors.last().unwrap().paths.clone();
    let (lo, hi) = crate::geom::bbox(outline.iter()).unwrap();
    assert!((hi[0] - lo[0] - 4.4).abs() < 0.3, "about the disc's 4.4 across: {lo:?} {hi:?}");
    // Emptied outside a small square in its middle.
    let square = app.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([5.0, 6.0], 1.0, 1.0, 0.0))], Prim::Free);
    app.selected = vec![square];
    app.selected_comp = Some(1);
    app.reset_component(false);
    let grid = crate::model3d::relief::component_height(&app.doc.components[1], 10.0, 10.0, 40_000);
    assert!(grid.sample(5.0, 6.0) > 0.0, "kept inside");
    assert_eq!(grid.sample(4.0, 6.0), 0.0, "gone outside");
    // The whole model scaled to a new top.
    app.model_dirty = true;
    let top = app.model_top().unwrap();
    assert!(app.scale_model_height(top * 2.0));
    app.model_dirty = true;
    assert!((app.model_top().unwrap() - top * 2.0).abs() < 1e-3);
}

#[test]
fn a_component_is_smoothed_and_baked() {
    let mut h = harness();
    h.state_mut().load_sample();
    h.run();
    let app = h.state_mut();
    // The flat plaque: its sharp edge softens.
    app.selected_comp = Some(0);
    let before = crate::model3d::relief::component_height(&app.doc.components[0], 10.0, 10.0, 40_000);
    assert!(app.smooth_component(crate::ui::model::modeltools::SmoothForm { blend: 1.0, keep_empty: true }));
    let after = crate::model3d::relief::component_height(&app.doc.components[0], 10.0, 10.0, 40_000);
    let near_edge = [0.62, 5.0];
    assert!(after.sample(near_edge[0], near_edge[1]) < before.sample(near_edge[0], near_edge[1]), "the rim comes down");
    assert!((after.sample(5.0, 5.0) - before.sample(5.0, 5.0)).abs() < 1e-3, "the middle stays");
    // Baking keeps the round shape as it is, as heights of its own.
    app.selected_comp = Some(1);
    let round = crate::model3d::relief::component_height(&app.doc.components[1], 10.0, 10.0, 40_000);
    app.bake_component();
    assert!(app.doc.components[1].surface.is_some());
    let baked = crate::model3d::relief::component_height(&app.doc.components[1], 10.0, 10.0, 40_000);
    assert!((baked.sample(5.0, 6.0) - round.sample(5.0, 6.0)).abs() < 1e-3);
    // With nothing selected, it says so.
    app.selected_comp = None;
    assert!(!app.smooth_component(Default::default()));
    assert!(app.message.is_some());
}

#[test]
fn a_component_bends_inside_an_envelope() {
    let mut h = harness();
    h.state_mut().load_sample();
    h.run();
    let app = h.state_mut();
    app.selected.clear();
    app.selected_comp = Some(1);
    app.start_xform(crate::ui::app::Xform::Distort);
    app.selected_comp = Some(1);
    assert!(app.envelope_check(crate::ui::drawing::distort::EnvelopeKind::BoundingBox).is_ok());
    let before = crate::model3d::relief::component_height(&app.doc.components[1], 10.0, 10.0, 40_000);
    assert!(app.apply_envelope(crate::ui::drawing::distort::EnvelopeKind::BoundingBox));
    let same = crate::model3d::relief::component_height(&app.doc.components[1], 10.0, 10.0, 40_000);
    assert!((same.sample(5.0, 6.0) - before.sample(5.0, 6.0)).abs() < 0.02, "a new envelope leaves it where it was");
    // Pulling the top right corner out to the right: the disc reaches further that way.
    let corner = app.envelope.as_ref().unwrap().corners[2];
    let far = [corner[0] + 2.0, corner[1]];
    assert_eq!(before.sample(far[0] - 0.6, corner[1] - 0.3), 0.0);
    app.move_envelope_corner(2, far);
    let bent = crate::model3d::relief::component_height(&app.doc.components[1], 10.0, 10.0, 40_000);
    let (lo, hi) = crate::geom::bbox(&app.doc.components[1].paths).unwrap();
    let (blo, bhi) = crate::geom::bbox(&crate::ui::model::modeltools::outline_of(&before)).unwrap();
    assert!(hi[0] > bhi[0] + 0.8, "wider at the top right: {hi:?} vs {bhi:?}");
    assert!((lo[0] - blo[0]).abs() < 0.1, "the left stays");
    assert!(bent.data.iter().cloned().fold(0.0f32, f32::max) > 0.0);
    app.bake_envelope();
    app.do_undo();
    let back = crate::model3d::relief::component_height(&app.doc.components[1], 10.0, 10.0, 40_000);
    assert!((back.sample(5.0, 6.0) - before.sample(5.0, 6.0)).abs() < 0.02, "undone in one step");
}

#[test]
fn a_vector_is_spun_into_a_component() {
    let mut h = job_with_square([5.0, 5.0]);
    let app = h.state_mut();
    let arc = app.doc.add_vector(vec![crate::geom::Path { pts: vec![[2.0, 2.0], [3.0, 2.4], [4.0, 2.0]], closed: false }], Prim::Free);
    app.selected = vec![arc];
    app.open_turn_spin();
    assert!(app.model_tools.turn.is_some());
    let form = crate::ui::model::modeltools::TurnForm { turn: false, scale_to_height: true, height: 0.3 };
    let comps = app.doc.components.len();
    assert!(app.turn_spin(form));
    assert_eq!(app.doc.components.len(), comps + 1);
    let c = app.doc.components.last().unwrap();
    assert!((c.height - 0.3).abs() < 1e-3, "scaled to the height asked: {}", c.height);
    app.selected.clear();
    assert!(!app.turn_spin(form));
    assert!(app.message.is_some());
}

#[test]
fn draft_is_added_as_a_new_component() {
    let mut h = harness();
    h.state_mut().load_sample();
    h.run();
    let app = h.state_mut();
    app.open_draft_model();
    assert_eq!(app.model_tools.draft, Some(crate::ui::model::modeltools::DRAFT_ANGLE));
    let comps = app.doc.components.len();
    assert!(app.draft_model(20.0));
    assert_eq!(app.doc.components.len(), comps + 1);
    assert_eq!(app.doc.components.last().unwrap().name, "Model With 20.0° Draft");
    assert_eq!(app.model_tools.last_draft, Some(20.0));
    app.do_undo();
    assert_eq!(app.doc.components.len(), comps);
    app.doc.components.clear();
    app.model_dirty = true;
    app.model_tools.draft = None;
    app.open_draft_model();
    assert!(app.model_tools.draft.is_none() && app.message.is_some());
}

#[test]
fn a_component_is_made_from_the_carve_preview() {
    let mut h = harness();
    h.state_mut().load_sample();
    h.run();
    let app = h.state_mut();
    app.doc.components.clear();
    app.model_dirty = true;
    assert!(!app.component_from_preview(), "no preview yet");
    assert!(app.message.take().is_some());
    let j = app.doc.job.clone();
    let mut sim = crate::model3d::relief::Sim::new(j.width, j.height, j.thickness, 40_000);
    let g = &mut sim.grid;
    for iy in 0..g.ny {
        for ix in 0..g.nx {
            let (x, y) = (ix as f64 * g.cell, iy as f64 * g.cell);
            if (2.0..=4.0).contains(&x) && (2.0..=4.0).contains(&y) {
                g.data[iy * g.nx + ix] = -0.3;
            }
        }
    }
    app.carve.sim = Some(sim);
    // The model's zero at the material's top: everything carved is below it.
    app.doc.machine.gap_below = None;
    app.doc.machine.gap_above = 0.0;
    assert!(!app.component_from_preview());
    assert!(app.message.take().is_some());
    // Its zero 0.1 above the bottom: the pocket floor stands 0.1 above it, the uncut top is left out.
    app.doc.machine.gap_below = Some(0.1);
    assert!(app.component_from_preview());
    let c = app.doc.components.last().unwrap();
    assert_eq!(c.name, "Toolpath Preview");
    let grid = crate::model3d::relief::component_height(c, j.width, j.height, 40_000);
    assert!((grid.sample(3.0, 3.0) - 0.1).abs() < 1e-3, "{}", grid.sample(3.0, 3.0));
    assert_eq!(grid.sample(7.0, 7.0), 0.0, "uncut, with no model: nothing");
}

#[test]
fn the_model_is_sliced_into_hidden_components_and_boundaries() {
    let mut h = harness();
    h.state_mut().load_sample();
    h.run();
    let app = h.state_mut();
    let top = app.model_top().unwrap();
    // As thick as the model: nothing to slice.
    app.doc.job.thickness = top + 0.1;
    app.open_slice_model();
    assert!(app.model_tools.slice.is_none() && app.message.take().is_some());
    app.doc.job.thickness = top / 2.5;
    app.open_slice_model();
    let form = app.model_tools.slice.clone().expect("the form opens");
    assert!(form.count >= 3 && !form.by_count);
    let (comps, layers) = (app.doc.components.len(), app.doc.layers.len());
    assert!(app.slice_model(form.clone()));
    let slices: Vec<_> = app.doc.components[comps..].iter().collect();
    assert_eq!(slices.len(), form.count, "one per slice");
    assert!(slices.iter().all(|c| !c.visible) && slices[0].name == "Slice 1");
    assert!(slices.iter().all(|c| c.height <= top / 2.5 + 1e-3), "none thicker than the material");
    assert!(app.doc.layers.len() > layers && app.doc.layers.iter().any(|l| l.name == "Slice 1"));
    app.do_undo();
    assert_eq!(app.doc.components.len(), comps);
    // By number: three slices of a third each.
    let three = crate::ui::model::modeltools::SliceForm { by_count: true, count: 3, boundaries: false, ..form };
    assert!(app.slice_model(three));
    assert_eq!(app.doc.components.len(), comps + 3);
}

#[test]
fn an_offset_model_is_added_as_a_new_component() {
    let mut h = harness();
    h.state_mut().load_sample();
    h.run();
    let app = h.state_mut();
    let comps = app.doc.components.len();
    app.open_offset_model();
    assert_eq!(app.model_tools.offset.map(|f| f.distance), Some(crate::ui::model::modeltools::OFFSET_DISTANCE_INCH), "inches at first");
    assert!(!app.offset_model(2.0), "more than 10% of 10 inches");
    assert!(app.message.take().unwrap().contains("10%"));
    let top = app.model_top().unwrap();
    assert!(app.offset_model(0.125));
    assert_eq!(app.doc.components.len(), comps + 1);
    let c = app.doc.components.last().unwrap();
    assert_eq!(c.name, "Model With 0.125 Offset");
    assert!((c.height - (top + 0.125)).abs() < 0.01, "{} {}", c.height, top);
    app.model_dirty = true;
    assert!((app.model_top().unwrap() - (top + 0.125)).abs() < 0.01, "it shows above the rest");
    app.do_undo();
    assert_eq!(app.doc.components.len(), comps);
    app.doc.components.clear();
    app.model_dirty = true;
    app.model_tools.offset = None;
    app.open_offset_model();
    assert!(app.model_tools.offset.is_none() && app.message.is_some(), "nothing to offset");
}

#[test]
fn a_component_is_split_in_two_by_a_vector() {
    let mut h = harness();
    h.state_mut().load_sample();
    h.run();
    let app = h.state_mut();
    let comps = app.doc.components.len();
    let height = |app: &crate::ui::app::App, i: usize, at: [f64; 2]| {
        crate::model3d::relief::component_height(&app.doc.components[i], 10.0, 10.0, 40_000).sample(at[0], at[1])
    };
    let (left, right) = ([4.0, 6.0], [6.0, 6.0]);
    assert!(height(app, 1, left) > 0.0 && height(app, 1, right) > 0.0);
    // Without exactly one vector, it says how to choose.
    app.selected_comp = Some(1);
    app.selected = Vec::new();
    app.split_component();
    assert!(app.message.take().is_some());
    assert_eq!(app.doc.components.len(), comps);
    // A line that misses it makes nothing.
    let aside = app.doc.add_vector(vec![crate::geom::Path { pts: vec![[0.5, 0.5], [0.5, 9.5]], closed: false }], Prim::Free);
    app.selected = vec![aside];
    app.split_component();
    assert!(app.message.take().is_some(), "not two areas");
    // An open line straight across the disc: a left part and a right one.
    let line = app.doc.add_vector(vec![crate::geom::Path { pts: vec![[5.0, 2.0], [5.0, 9.9]], closed: false }], Prim::Free);
    app.selected = vec![line];
    let before = height(app, 1, left);
    app.split_component();
    assert!(app.message.is_none(), "{:?}", app.message);
    assert_eq!(app.doc.components.len(), comps + 1);
    let (a, b) = (height(app, 1, left), height(app, 1, right));
    let (c, d) = (height(app, 2, left), height(app, 2, right));
    assert!((a > 0.0) != (b > 0.0) && (c > 0.0) != (d > 0.0) && (a > 0.0) != (c > 0.0), "{a} {b} {c} {d}");
    assert!((a.max(c) - before).abs() < 1e-3, "the heights stay");
    assert!(app.doc.components[2].name.ends_with("(2)"));
    // A closed square: what's inside, then the rest.
    let part = if a > 0.0 { 1 } else { 2 };
    let square = app.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([4.0, 6.0], 0.8, 0.8, 0.0))], Prim::Free);
    app.selected = vec![square];
    app.selected_comp = Some(part);
    app.split_component();
    assert_eq!(app.doc.components.len(), comps + 2);
    assert!(height(app, part, [4.0, 6.0]) > 0.0 && height(app, part, [3.2, 6.0]) == 0.0, "inside first");
    assert!(height(app, part + 1, [3.2, 6.0]) > 0.0 && height(app, part + 1, [4.0, 6.0]) == 0.0, "then outside");
    // Undone in one step.
    app.do_undo();
    assert_eq!(app.doc.components.len(), comps + 1);
}

/// With a component chosen and no shape, Up and Down move through the component list and
/// stop at its ends, and Delete takes the component away.
#[test]
fn component_list_takes_the_arrow_and_delete_keys() {
    let mut h = harness();
    h.state_mut().load_sample();
    h.state_mut().left_tab = crate::ui::app::LeftTab::Modeling;
    h.state_mut().selected.clear();
    h.state_mut().selected_comp = Some(0);
    h.run();
    let count = h.state().doc.components.len();
    assert!(count >= 2, "the sample has {count} components");
    h.key_press(egui::Key::ArrowDown);
    h.run();
    assert_eq!(h.state().selected_comp, Some(1));
    h.key_press(egui::Key::ArrowUp);
    h.run();
    h.key_press(egui::Key::ArrowUp);
    h.run();
    assert_eq!(h.state().selected_comp, Some(0), "it stops at the top");
    h.key_press(egui::Key::Delete);
    h.run();
    assert_eq!(h.state().doc.components.len(), count - 1);
    assert_eq!(h.state().selected_comp, None);
}

/// Add Zero Plane puts a flat component under the whole model, so a dish cut after it goes
/// below zero and a 3D finishing toolpath then carves it into the material.
#[test]
fn a_zero_plane_lets_a_dish_go_into_the_material() {
    let mut h = job_with_square([5.0, 5.0]);
    let id = h.state().doc.vectors[0].id;
    h.state_mut().selected = vec![id];
    h.state_mut().open_shape_form(None);
    let crate::ui::app::LeftForm::Shape(mut f) = h.state().left.clone() else { panic!("the shape form") };
    f.combine = crate::model3d::relief::Combine::Subtract;
    f.profile = crate::model3d::relief::Profile::Round;
    f.height = 0.25;
    h.state_mut().add_component(f);
    h.state_mut().refresh_model();
    assert!(h.state().model.as_ref().is_none_or(|m| m.data.iter().all(|v| *v == 0.0)), "nothing to cut into");
    h.state_mut().left_tab = crate::ui::app::LeftTab::Modeling;
    h.state_mut().left = LeftForm::None;
    h.run();
    click(&mut h, "Add Zero Plane");
    assert_eq!(h.state().doc.components[0].name, "Zero Plane");
    assert!(h.state().doc.components[0].whole);
    h.state_mut().refresh_model();
    let low = h.state().model.as_ref().unwrap().data.iter().cloned().fold(0.0f32, f32::min);
    assert!(low < -0.2, "the dish goes below zero: {low}");
    h.state_mut().do_undo();
    assert!(h.state().doc.components.iter().all(|c| c.name != "Zero Plane"), "one step to undo");
}

/// Create Textured Area Component repeats the chosen component inside the chosen closed shape,
/// as a new component, and hides the tile.
#[test]
fn a_component_repeats_inside_a_shape_as_a_texture() {
    let mut h = job_with_square([2.0, 2.0]);
    let id = h.state().doc.vectors[0].id;
    h.state_mut().selected = vec![id];
    h.state_mut().open_shape_form(None);
    let LeftForm::Shape(f) = h.state().left.clone() else { panic!("the shape form") };
    h.state_mut().add_component(f);
    h.state_mut().left = LeftForm::None;
    let bound =
        h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(vec![[1.0, 4.0], [9.0, 4.0], [9.0, 9.0], [1.0, 9.0]])], Prim::Free);
    h.state_mut().selected = vec![bound];
    h.state_mut().selected_comp = Some(0);
    h.state_mut().open_texture_area();
    assert!(h.state().model_tools.texture.is_some());
    h.run();
    click(&mut h, "Apply");
    let cs = &h.state().doc.components;
    assert_eq!(cs.len(), 2);
    assert!(!cs[0].visible, "the tile is hidden");
    assert!(cs[1].name.starts_with("Texture Area"));
    h.state_mut().refresh_model();
    let m = h.state().model.clone().unwrap();
    assert_eq!(m.sample(5.0, 2.0), 0.0, "nothing outside the boundary");
    assert!((4..9).any(|y| m.sample(5.0, y as f64 + 0.5) > 0.0), "tiles inside it");
    assert!(h.state().model_tools.texture.is_none());
    h.state_mut().do_undo();
    assert_eq!(h.state().doc.components.len(), 1);
}

/// A two-sided job: 1 and 2 choose the side, what's drawn goes on the side in use, only that
/// side's shapes and toolpaths show and can be chosen, and the rulers turn orange underneath.
#[test]
fn a_two_sided_job_keeps_each_side_apart() {
    let mut h = job_with_square([5.0, 5.0]);
    let top = h.state().doc.vectors[0].id;
    h.state_mut().doc.job.two_sided = true;
    h.run();
    h.key_press(egui::Key::Num2);
    h.run();
    assert_eq!(h.state().doc.active_face, 1);
    assert!(h.query_by_label("Toggle Top / Bottom Side").is_some(), "the side button shows");
    let bottom = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle([3.0, 3.0], 1.0))], Prim::Free);
    assert_eq!(h.state().doc.vectors.iter().find(|v| v.id == bottom).unwrap().face, 1);
    // Select all takes only the bottom side's shape.
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run();
    assert_eq!(h.state().selected, vec![bottom]);
    // A toolpath made now is the bottom side's, and is listed only there.
    h.state_mut().right_open = true;
    h.state_mut().start_op(crate::cam::toolpath::OpKind::Profile);
    h.state_mut().calculate_op();
    h.state_mut().right = RightMode::List;
    h.run();
    assert_eq!(h.state().doc.toolpaths[0].face, 1);
    assert!(h.query_by_label("Toolpaths (Bottom)").is_some());
    h.key_press(egui::Key::Num1);
    h.run();
    assert_eq!(h.state().doc.active_face, 0);
    assert!(h.state().selected.is_empty(), "changing side drops the selection");
    assert!(h.query_by_label("Toolpaths (Top)").is_some());
    assert!(!h.state().doc.toolpaths.iter().any(|t| h.state().doc.toolpath_on_side(t)), "the top side has none");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run();
    assert_eq!(h.state().selected, vec![top]);
    // Turning the block the other way puts the bottom side's shapes half a turn round the middle.
    h.state_mut().change_flip_direction();
    assert!(h.state().doc.job.flip_around_y);
    let (lo, hi) = crate::geom::bbox(&h.state().doc.vectors.iter().find(|v| v.id == bottom).unwrap().paths).unwrap();
    assert!(((lo[0] + hi[0]) / 2.0 - 7.0).abs() < 1e-6 && ((lo[1] + hi[1]) / 2.0 - 7.0).abs() < 1e-6);
    // One step undoes it.
    h.state_mut().do_undo();
    assert!(!h.state().doc.job.flip_around_y);
    let (lo, hi) = crate::geom::bbox(&h.state().doc.vectors.iter().find(|v| v.id == bottom).unwrap().paths).unwrap();
    assert!(((lo[0] + hi[0]) / 2.0 - 3.0).abs() < 1e-6, "back where it was");
    // A single-sided job shows everything again.
    h.state_mut().doc.job.two_sided = false;
    assert!(h.state().doc.vectors.iter().all(|v| h.state().doc.shows(v)));
}

/// Copied to the other face, shapes and 3D shapes lie right through the material from where they
/// were, and 3D shapes on one face only make that face's model.
#[test]
fn what_is_copied_to_the_other_face_lies_behind() {
    let mut h = two_components();
    h.state_mut().doc.job.two_sided = true;
    h.state_mut().doc.job.flip_around_y = true;
    let id = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle([2.0, 3.0], 1.0))], Prim::Free);
    h.state_mut().selected = vec![id];
    h.state_mut().copy_to_other_face();
    let copy = h.state().doc.vectors.last().unwrap();
    let (lo, hi) = crate::geom::bbox(&copy.paths).unwrap();
    assert_eq!((copy.face, copy.id == id), (1, false));
    assert!(((lo[0] + hi[0]) / 2.0 - 8.0).abs() < 1e-6 && ((lo[1] + hi[1]) / 2.0 - 3.0).abs() < 1e-6);
    let at = |h: &mut Harness<'static, App>, x: f64| {
        h.state_mut().refresh_model();
        h.state().model.as_ref().unwrap().sample(x, 5.0)
    };
    // Block 1 stands at 7: its copy at 3 underneath, where block 0 is too, being on both.
    h.state_mut().copy_component_to_other_face(1);
    assert!((at(&mut h, 3.0) - 0.2).abs() < 1e-3 && (at(&mut h, 7.0) - 0.3).abs() < 1e-3);
    h.state_mut().set_active_face(1);
    assert!((at(&mut h, 3.0) - 0.5).abs() < 1e-3 && at(&mut h, 7.0) == 0.0);
    h.state_mut().put_component_on_face(0, true);
    h.state_mut().set_active_face(0);
    assert!(at(&mut h, 3.0) == 0.0 && (at(&mut h, 7.0) - 0.3).abs() < 1e-3);
    // A 3D shape with heights of its own is turned over the same way.
    let a = h.state_mut();
    a.selected_comp = Some(1);
    a.bake_component();
    a.copy_component_to_other_face(1);
    a.doc.components[2].visible = false;
    a.set_active_face(1);
    assert!((at(&mut h, 3.0) - 0.5).abs() < 1e-3 && at(&mut h, 7.0) == 0.0);
    // A one-sided job has them all.
    h.state_mut().doc.job.two_sided = false;
    h.state_mut().model_dirty = true;
    assert!((at(&mut h, 7.0) - 0.3).abs() < 1e-3);
}

/// Preview All Sides: the bottom side's toolpaths cut their side of the same block, turned over
/// the way the job flips, and where the two sides' cuts meet the material is gone.
#[test]
fn both_sides_preview_as_one_block() {
    use crate::cam::toolpath::{Move, OpKind};
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().doc.job.two_sided = true;
    h.state_mut().right_open = true;
    let t = h.state().doc.job.thickness;
    // A slot 0.3 deep from the top along y = 3, and one 0.3 deep from underneath at the same spot
    // (around X, y on the bottom is H - y).
    let slot = |y: f64| -> Vec<Move> {
        let mut m = vec![Move { p: [1.0, y, 0.5], rapid: true, join: false }];
        m.push(Move { p: [1.0, y, -0.3], rapid: false, join: false });
        m.push(Move { p: [9.0, y, -0.3], rapid: false, join: false });
        m.push(Move { p: [9.0, y, 0.5], rapid: true, join: false });
        m
    };
    let mut op =
        crate::cam::toolpath::blank_op(OpKind::Profile, "p".into(), crate::cam::toolpath::default_tools()[0].clone(), 0.5, Vec::new());
    op.tool.dia = 0.5;
    for (face, y) in [(0u8, 3.0), (1u8, 10.0 - 3.0)] {
        let moves = std::sync::Arc::new(slot(y));
        h.state_mut().doc.toolpaths.push(crate::ui::app::Toolpath {
            group: None,
            op: op.clone(),
            visible: true,
            color: [0, 0, 0],
            moves,
            kept_moves: None,
            kept_steps: None,
            face,
            sheet: 0,
        });
    }
    // A bottom-only slot elsewhere, which doesn't meet anything from the top.
    h.state_mut().doc.toolpaths.push(crate::ui::app::Toolpath {
        group: None,
        op: op.clone(),
        visible: true,
        color: [0, 0, 0],
        moves: std::sync::Arc::new(slot(10.0 - 7.0)),
        kept_moves: None,
        kept_steps: None,
        face: 1,
        sheet: 0,
    });
    assert!(t < 0.6 + 1e-9, "0.3 from each side reaches through {t}");
    h.state_mut().preview_all_sides();
    h.state_mut().finish_preview();
    let sim = h.state().carve.sim.clone().unwrap();
    let at = |x: f64, y: f64| {
        let g = &sim.grid;
        sim.is_through((x / g.cell).round() as usize, (y / g.cell).round() as usize)
    };
    assert!(at(5.0, 3.0), "the two slots meet: through");
    assert!(!at(5.0, 7.0), "the bottom slot alone stays hidden underneath");
    assert!(!at(5.0, 5.0), "uncut");
    // Previewing one side again starts afresh, without the other side.
    h.state_mut().carve.floor = None;
    h.state_mut().carve.sim = None;
    h.state_mut().preview(vec![0]);
    h.state_mut().finish_preview();
    let sim = h.state().carve.sim.clone().unwrap();
    let g = &sim.grid;
    assert!(!sim.is_through((5.0 / g.cell).round() as usize, (3.0 / g.cell).round() as usize));
}

/// With the bottom side active, Preview All Sides carves the bottom as the side looked at, and the
/// top side's cuts meet it from the other side, the active side first.
#[test]
fn both_sides_preview_from_the_active_side() {
    use crate::cam::toolpath::{Move, OpKind};
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().doc.job.two_sided = true;
    let slot = |y: f64| -> std::sync::Arc<Vec<Move>> {
        std::sync::Arc::new(vec![
            Move { p: [1.0, y, 0.5], rapid: true, join: false },
            Move { p: [1.0, y, -0.3], rapid: false, join: false },
            Move { p: [9.0, y, -0.3], rapid: false, join: false },
            Move { p: [9.0, y, 0.5], rapid: true, join: false },
        ])
    };
    let mut op =
        crate::cam::toolpath::blank_op(OpKind::Profile, "p".into(), crate::cam::toolpath::default_tools()[0].clone(), 0.5, Vec::new());
    op.tool.dia = 0.5;
    // From the top at y = 3 (on the bottom that's y = 7), and a top-only slot at y = 8.
    for (face, y) in [(0u8, 3.0), (1u8, 7.0), (0u8, 8.0)] {
        h.state_mut().doc.toolpaths.push(crate::ui::app::Toolpath {
            group: None,
            op: op.clone(),
            visible: false,
            color: [0, 0, 0],
            moves: slot(y),
            kept_moves: None,
            kept_steps: None,
            face,
            sheet: 0,
        });
    }
    h.state_mut().set_active_face(1);
    h.state_mut().preview_all_sides();
    h.state_mut().finish_preview();
    let sim = h.state().carve.sim.clone().unwrap();
    let at = |x: f64, y: f64| sim.is_through((x / sim.grid.cell).round() as usize, (y / sim.grid.cell).round() as usize);
    assert!(at(5.0, 7.0), "seen from the bottom, the slots meet at its y = 7");
    assert!(!at(5.0, 2.0), "the top-only slot (bottom y = 2) doesn't go through");
    assert_eq!(h.state().doc.active_face, 1, "the active side stays active");
}

/// Sculpt Visible Model: the chosen component becomes heights, a stroke of Deposit raises it in
/// the model, each stroke is one undo step, and Close finishes.
#[test]
fn sculpting_raises_the_model_under_the_brush() {
    let mut h = job_with_square([5.0, 5.0]);
    let id = h.state().doc.vectors[0].id;
    h.state_mut().selected = vec![id];
    h.state_mut().open_shape_form(None);
    let LeftForm::Shape(f) = h.state().left.clone() else { panic!("the shape form") };
    h.state_mut().add_component(f);
    h.state_mut().left = LeftForm::None;
    h.state_mut().selected_comp = Some(0);
    h.state_mut().refresh_model();
    let before = h.state().model.as_ref().unwrap().sample(5.0, 5.0);
    h.state_mut().open_sculpt();
    assert!(h.state().sculpt.is_some() && h.state().view3d);
    h.state_mut().sculpt.as_mut().unwrap().tool = crate::ui::model::sculpt::SculptTool::Deposit;
    h.state_mut().sculpt_at([5.0, 5.0], true, false);
    h.state_mut().sculpt_at([5.1, 5.0], false, false);
    h.state_mut().refresh_model();
    let after = h.state().model.as_ref().unwrap().sample(5.0, 5.0);
    assert!(after > before + 1e-3, "{before} -> {after}");
    assert!(h.state().doc.components[0].surface.is_some(), "now heights of its own");
    h.state_mut().do_undo();
    h.state_mut().refresh_model();
    assert!((h.state().model.as_ref().unwrap().sample(5.0, 5.0) - before).abs() < 1e-3, "one undo step for the stroke");
    h.run();
    click(&mut h, "Close");
    assert!(h.state().sculpt.is_none());
}

/// The whole model sculpted at once: one component over the others, which are hidden.
#[test]
fn the_whole_model_is_sculpted() {
    let mut h = two_components();
    h.state_mut().sculpt_whole_model();
    h.run();
    let a = h.state();
    assert_eq!(a.sculpt.as_ref().map(|s| s.comp), Some(2));
    assert_eq!(a.doc.components.iter().map(|c| c.visible).collect::<Vec<_>>(), [false, false, true]);
    assert!((a.model.as_ref().unwrap().sample(7.0, 5.0) - 0.3).abs() < 1e-3);
    // The brush takes a component's shape.
    click(&mut h, "Brush presets");
    click(&mut h, "Build up gently");
    assert_eq!(h.state().sculpt.as_ref().unwrap().tool, crate::ui::model::sculpt::SculptTool::Deposit);
}

/// Emboss Component: the chosen component's heights become the shape of its slopes, at 10% of
/// its height at first, in one undo step.
#[test]
fn emboss_flattens_a_component() {
    let mut h = job_with_square([5.0, 5.0]);
    let id = h.state().doc.vectors[0].id;
    h.state_mut().selected = vec![id];
    h.state_mut().open_shape_form(None);
    let LeftForm::Shape(mut f) = h.state().left.clone() else { panic!("the shape form") };
    f.profile = crate::model3d::relief::Profile::Round;
    h.state_mut().add_component(f);
    h.state_mut().left = LeftForm::None;
    h.state_mut().selected_comp = Some(0);
    h.state_mut().refresh_model();
    let tall = h.state().model.as_ref().unwrap().max();
    h.state_mut().open_emboss();
    h.run();
    click(&mut h, "Apply");
    assert!(h.state().model_tools.emboss.is_none());
    h.state_mut().refresh_model();
    let flat = h.state().model.as_ref().unwrap().max();
    assert!(flat < tall * 0.11 && flat > 0.0, "{tall} -> {flat}");
    h.state_mut().do_undo();
    h.state_mut().refresh_model();
    assert!((h.state().model.as_ref().unwrap().max() - tall).abs() < 1e-4);
}

/// Two Rail Sweep: the first two chosen shapes are the rails, the open ones after them the cross
/// sections, and Apply makes a component between the rails.
#[test]
fn two_rails_and_a_section_make_a_component() {
    let mut h = job_with_square([5.0, 5.0]);
    let a = h.state_mut().doc.add_vector(vec![crate::geom::Path::open(vec![[1.0, 2.0], [9.0, 2.0]])], Prim::Free);
    let b = h.state_mut().doc.add_vector(vec![crate::geom::Path::open(vec![[1.0, 4.0], [9.0, 4.0]])], Prim::Free);
    let arch = h.state_mut().doc.add_vector(vec![crate::geom::Path::open(vec![[0.0, 0.0], [0.5, 0.3], [1.0, 0.0]])], Prim::Free);
    h.state_mut().selected = vec![a, b, arch];
    h.state_mut().open_two_rail_sweep();
    let form = h.state().model_tools.sweep.clone().unwrap();
    assert_eq!(form.rails, vec![a, b]);
    assert_eq!(form.sections, vec![arch]);
    assert!(form.scale_with_width && form.between_spans && !form.fill_centre && !form.exact_height, "the starting choices");
    h.run();
    click(&mut h, "Apply");
    assert_eq!(h.state().doc.components.len(), 1);
    h.state_mut().refresh_model();
    let m = h.state().model.clone().unwrap();
    assert!(m.sample(5.0, 3.0) > 0.4, "the arch scaled to the 2 between the rails: {}", m.sample(5.0, 3.0));
    assert_eq!(m.sample(5.0, 6.0), 0.0);
}

/// Extrude and Weave: the rails chosen first, the open cross section last, and Apply makes a
/// component along the rails, with the usual starting choices.
#[test]
fn a_section_extruded_along_a_rail_makes_a_component() {
    let mut h = job_with_square([5.0, 5.0]);
    let rail = h.state_mut().doc.add_vector(vec![crate::geom::Path::open(vec![[1.0, 2.0], [9.0, 2.0]])], Prim::Free);
    let bump = h.state_mut().doc.add_vector(vec![crate::geom::Path::open(vec![[0.0, 0.0], [0.5, 0.3], [1.0, 0.0]])], Prim::Free);
    h.state_mut().selected = vec![rail, bump];
    h.state_mut().open_extrude();
    let form = h.state().model_tools.extrude.clone().unwrap();
    assert_eq!((form.rails.clone(), form.sections.clone()), (vec![rail], vec![bump]));
    assert!(form.sharp_corners && !form.weave && (form.under - 0.7).abs() < 1e-9 && (form.over - 1.3).abs() < 1e-9);
    h.run();
    click(&mut h, "Apply");
    assert_eq!(h.state().doc.components.len(), 1);
    h.state_mut().refresh_model();
    assert!(h.state().model.as_ref().unwrap().sample(5.0, 2.0) > 0.25);
}

/// Extrude and Weave checks the rails first, then the cross section, with its own
/// messages, and makes one rail of every path of a chosen vector.
#[test]
fn extrude_checks_rails_then_section_and_uses_every_path() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().extrude(&crate::model3d::sweep::ExtrudeForm::default());
    assert!(h.state().message.as_deref().unwrap().contains("rails"));
    let two = h.state_mut().doc.add_vector(
        vec![crate::geom::Path::open(vec![[1.0, 2.0], [9.0, 2.0]]), crate::geom::Path::open(vec![[1.0, 8.0], [9.0, 8.0]])],
        Prim::Free,
    );
    let form = crate::model3d::sweep::ExtrudeForm { rails: vec![two], ..Default::default() };
    assert!(!h.state_mut().extrude(&form));
    assert!(h.state().message.as_deref().unwrap().contains("cross section"));
    let bump = h.state_mut().doc.add_vector(vec![crate::geom::Path::open(vec![[0.0, 0.0], [0.5, 0.3], [1.0, 0.0]])], Prim::Free);
    assert!(h.state_mut().extrude(&crate::model3d::sweep::ExtrudeForm { sections: vec![bump], ..form }));
    h.state_mut().refresh_model();
    let m = h.state().model.as_ref().unwrap();
    assert!(m.sample(5.0, 2.0) > 0.25 && m.sample(5.0, 8.0) > 0.25, "both paths carry the section");
}

/// Extrude and Weave with no cross section uses the chosen component, repeated along the rail.
#[test]
fn the_chosen_component_is_extruded_along_a_rail() {
    let mut h = job_with_square([5.0, 5.0]);
    let bead = h.state().doc.components.len();
    h.state_mut().doc.components.push(crate::model3d::relief::Component {
        name: "Bead".into(),
        paths: vec![crate::geom::Path::closed(crate::geom::circle([1.0, 9.0], 0.4))],
        profile: crate::model3d::relief::Profile::Round,
        height: 0.3,
        base: 0.0,
        combine: crate::model3d::relief::Combine::Add,
        visible: false,
        surface: None,
        whole: false,
        ..Default::default()
    });
    let rail = h.state_mut().doc.add_vector(vec![crate::geom::Path::open(vec![[1.0, 2.0], [9.0, 2.0]])], Prim::Free);
    h.state_mut().selected = vec![rail];
    h.state_mut().open_extrude();
    h.state_mut().selected_comp = Some(bead);
    h.run();
    click(&mut h, "Apply");
    assert_eq!(h.state().doc.components.len(), bead + 2);
    h.state_mut().refresh_model();
    let m = h.state().model.as_ref().unwrap();
    let top = (0..80).map(|k| m.sample(1.0 + k as f64 * 0.1, 2.0)).fold(0.0f32, f32::max);
    assert!(top > 0.2, "{top}");
}

/// Two Rail Sweep takes rails in left and right pairs, and sweeps each pair
/// with the same cross section; an odd number of rails is refused.
#[test]
fn two_rail_sweep_sweeps_every_pair_of_rails() {
    let mut h = job_with_square([5.0, 5.0]);
    let line = |h: &mut Harness<'static, App>, a: [f64; 2], b: [f64; 2]| {
        h.state_mut().doc.add_vector(vec![crate::geom::Path::open(vec![a, b])], Prim::Free)
    };
    let (l1, r1) = (line(&mut h, [1.0, 1.0], [9.0, 1.0]), line(&mut h, [1.0, 2.0], [9.0, 2.0]));
    let (l2, r2) = (line(&mut h, [1.0, 7.0], [9.0, 7.0]), line(&mut h, [1.0, 8.0], [9.0, 8.0]));
    let section = h.state_mut().doc.add_vector(vec![crate::geom::Path::open(vec![[0.0, 0.0], [0.5, 0.3], [1.0, 0.0]])], Prim::Free);
    let mut form = crate::model3d::sweep::SweepForm { rails: vec![l1, r1, l2], sections: vec![section], ..Default::default() };
    assert!(!h.state_mut().two_rail_sweep(&form));
    assert!(h.state().message.as_deref().unwrap().contains("pairs"));
    form.rails.push(r2);
    assert!(h.state_mut().two_rail_sweep(&form));
    h.state_mut().refresh_model();
    let m = h.state().model.as_ref().unwrap();
    assert!(m.sample(5.0, 1.5) > 0.1 && m.sample(5.0, 7.5) > 0.1, "both pairs swept");
    assert!(m.sample(5.0, 4.5) < 0.05, "nothing between the pairs");
}

/// The stock panel, Burin's own layout: pills choose the faces and the units, and the height zero
/// is clicked on the board's front edge; the sizes are written on the picture of the board.
#[test]
fn the_stock_panel_sets_faces_units_and_height_zero_from_its_picture() {
    let mut h = job_with_square([5.0, 5.0]);
    click(&mut h, "Stock & origin...");
    h.run();
    click(&mut h, "Two faces");
    assert!(h.state().doc.job.two_sided);
    click(&mut h, "Z zero on the machine bed");
    assert!(h.state().doc.job.z_on_bed);
    click(&mut h, "Z zero on the material surface");
    assert!(!h.state().doc.job.z_on_bed);
    click(&mut h, "mm");
    assert_eq!(h.state().doc.job.units, Units::Mm);
    click(&mut h, "Datum TopRight");
    assert_eq!(h.state().doc.job.datum, Datum::TopRight);
    click(&mut h, "OK");
    assert!(matches!(h.state().left, LeftForm::None));
}

/// Create Vector Texture, as the person asked: wavy lines across the
/// material (or the chosen shapes), shown while the settings change, made on a named layer.
#[test]
fn a_vector_texture_fills_the_material_or_the_chosen_shape() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().selected.clear();
    h.state_mut().start_xform(crate::ui::app::Xform::WaveTexture);
    h.run();
    let shown = h.state().wave_preview.as_ref().map_or(0, |p| p.1.len());
    assert!(shown > 10, "the lines show before anything is made: {shown}");
    if let crate::ui::app::LeftForm::Xform(f) = &mut h.state_mut().left {
        f.wave_layer = true;
        f.wave_layer_name = "Waves".into();
    }
    let before = h.state().doc.vectors.len();
    h.state_mut().apply_xform();
    let a = h.state();
    assert_eq!(a.doc.vectors.len(), before + 1);
    let made = a.doc.vectors.last().unwrap();
    assert!(made.paths.len() > 10 && made.paths.iter().all(|p| !p.closed));
    assert_eq!(a.doc.layers[made.layer].name, "Waves");
    let (lo, hi) = crate::geom::bbox(&made.paths).unwrap();
    assert!(lo[0] >= -1e-6 && lo[1] >= -1e-6 && hi[0] <= a.doc.job.width + 1e-6 && hi[1] <= a.doc.job.height + 1e-6);
}

#[test]
fn swapping_the_faces_puts_each_sides_shapes_and_toolpaths_on_the_other() {
    let mut h = square_with_profile();
    h.state_mut().doc.job.two_sided = true;
    h.run();
    assert_eq!((h.state().doc.vectors[0].face, h.state().doc.toolpaths[0].face), (0, 0));
    click(&mut h, "Edit");
    click(&mut h, "Swap the two faces");
    assert_eq!((h.state().doc.vectors[0].face, h.state().doc.toolpaths[0].face), (1, 1));
    click(&mut h, "Undo");
    assert_eq!((h.state().doc.vectors[0].face, h.state().doc.toolpaths[0].face), (0, 0));
}

/// A job with two flat 3D shapes side by side, the modelling tab open.
fn two_components() -> Harness<'static, App> {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let a = h.state_mut();
    for (k, x) in [3.0, 7.0].into_iter().enumerate() {
        a.doc.components.push(crate::model3d::relief::Component {
            name: format!("Block {k}"),
            paths: vec![crate::geom::Path::closed(crate::geom::rect([x, 5.0], 3.0, 3.0, 0.0))],
            height: 0.2 + 0.1 * k as f64,
            ..Default::default()
        });
    }
    a.model_dirty = true;
    a.left_tab = crate::ui::app::LeftTab::Modeling;
    h.run();
    h
}

#[test]
fn components_go_from_level_to_level_and_a_level_goes_with_its_own() {
    let mut h = two_components();
    h.state_mut().view3d = true;
    click(&mut h, "Add a level");
    assert_eq!(h.state().doc.levels.len(), 2, "what was there makes the first");
    // Dragged onto the second level's line, then a copy back onto the first one's.
    let centre = |h: &Harness<'static, App>, label: &str| h.get_by_label(label).rect().center();
    let level = |h: &Harness<'static, App>, n: &str| {
        h.get_all_by_label(n).min_by(|a, b| a.rect().min.x.total_cmp(&b.rect().min.x)).unwrap().rect().center()
    };
    let (from, to) = (centre(&h, "Move Block 0"), level(&h, "Level 2"));
    drag(&mut h, from, to);
    h.run();
    let on = |h: &Harness<'static, App>| -> Vec<(String, u64)> {
        h.state().doc.components.iter().map(|c| (c.name.clone(), c.level.unwrap())).collect()
    };
    assert_eq!(on(&h), vec![("Block 1".to_string(), 0), ("Block 0".to_string(), 1)]);
    assert!(h.state().model.as_ref().unwrap().sample(3.0, 5.0) > 0.1);
    // Taken away with what's on it, then undone.
    let at = level(&h, "Level 2");
    right_click_at(&mut h, at);
    click(&mut h, "Delete the level and its components");
    h.run();
    assert_eq!(on(&h), vec![("Block 1".to_string(), 0)]);
    assert!(h.state().model.as_ref().unwrap().sample(3.0, 5.0) < 1e-6);
    click(&mut h, "Undo");
    assert_eq!((h.state().doc.components.len(), h.state().doc.levels.len()), (2, 2));
    let saved = h.state().doc.to_text().unwrap();
    assert!(saved.starts_with("{\"format\":2,"), "an older Burin would put it together wrong");
}

#[test]
fn a_level_is_clipped_to_a_shape() {
    let mut h = two_components();
    click(&mut h, "Add a level");
    let a = h.state_mut();
    let prim = Prim::Rect { c: [3.0, 5.0], w: 1.0, h: 1.0, corner: 0.0 };
    let id = a.doc.add_vector(prim.paths(), prim);
    a.selected = vec![id];
    a.view3d = true;
    h.run();
    let at = h.get_by_label("Level 1").rect().center();
    right_click_at(&mut h, at);
    click(&mut h, "Clip it to the selected shapes");
    h.run();
    let height = |h: &Harness<'static, App>, x: f64| h.state().model.as_ref().unwrap().sample(x, 5.0);
    assert!(height(&h, 3.0) > 0.1 && height(&h, 4.0) < 1e-6 && height(&h, 7.0) < 1e-6);
    let at = h.get_by_label("Level 1").rect().center();
    right_click_at(&mut h, at);
    click(&mut h, "Stop clipping it");
    h.run();
    assert!(height(&h, 7.0) > 0.1);
}

/// Where a place on the drawing is in the 3D view.
fn in_3d(h: &Harness<'static, App>, p: [f64; 2]) -> Pos2 {
    let a = h.state();
    crate::ui::model::view3d::Projection::new(a.cam, a.view_rect, a.doc.job.width, a.doc.job.height).project(p[0] as f32, p[1] as f32, 0.0)
}

/// Replace below: the plane's change shows at once, Cancel takes it back, OK is one step of undo.
#[test]
fn what_is_under_a_plane_is_replaced() {
    let mut h = two_components();
    h.state_mut().selected_comp = Some(1);
    h.state_mut().open_replace_below();
    h.state_mut().replace_below.as_mut().unwrap().plane = 0.1;
    h.state_mut().replace_below_now();
    h.run();
    // Taller than the plane, it's all still there.
    let at = |h: &mut Harness<'static, App>, x: f64| {
        h.state_mut().refresh_model();
        h.state().model.as_ref().unwrap().sample(x, 5.0)
    };
    assert!((at(&mut h, 7.0) - 0.3).abs() < 1e-3);
    click(&mut h, "Another component");
    assert!((at(&mut h, 3.0) - 0.4).abs() < 1e-3, "the other one's shape twice, until OK");
    click(&mut h, "OK");
    assert!((at(&mut h, 3.0) - 0.2).abs() < 1e-3);
    assert!(!h.state().doc.components[0].visible && h.state().replace_below.is_none());
    h.state_mut().do_undo();
    assert!(h.state().doc.components[0].visible && h.state().doc.components[1].surface.is_none());
    // Taken back by Cancel, and the plane put where the model is double-clicked.
    h.state_mut().open_replace_below();
    h.run();
    let a = h.state();
    let proj = crate::ui::model::view3d::Projection::new(a.cam, a.view_rect, a.doc.job.width, a.doc.job.height);
    let top = 0.3 - a.model_sunk();
    let p = proj.project(7.0, 5.0, top as f32);
    let found = proj.meets(p, a.model.as_ref().unwrap(), a.model_sunk()).unwrap();
    assert!((found[0] - 7.0).abs() < 0.05 && (found[1] - 5.0).abs() < 0.05, "{found:?}");
    h.run();
    click(&mut h, "Cancel");
    assert!(h.state().doc.components[1].surface.is_none());
}

#[test]
fn the_drawing_is_worked_on_in_the_3d_view() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().view3d = true;
    h.run_steps(4);
    click(&mut h, "Show the drawing in the 3D view, and draw there");
    click(&mut h, "Draw rectangle");
    h.run_steps(4);
    assert!(h.state().view3d, "it stays in the 3D view");
    let (a, b) = (in_3d(&h, [2.0, 2.0]), in_3d(&h, [5.0, 4.0]));
    drag(&mut h, a, b);
    let id = h.state().doc.vectors[0].id;
    let (lo, hi) = box_of(&h, id);
    assert!((lo[0] - 2.0).abs() < 0.1 && (hi[0] - 5.0).abs() < 0.1 && (hi[1] - 4.0).abs() < 0.1, "{lo:?} {hi:?}");
    click(&mut h, "Close");
    // On nothing, a drag turns the view; a click lets go of the shape.
    let yaw = h.state().cam.yaw;
    let (a, b) = (in_3d(&h, [8.0, 8.0]), in_3d(&h, [9.0, 8.0]));
    drag(&mut h, a, b);
    assert!((h.state().cam.yaw - yaw).abs() > 0.05);
    let at = in_3d(&h, [8.0, 8.0]);
    click_at(&mut h, at);
    assert!(h.state().selected.is_empty());
    // Chosen, with its handles, it is moved.
    for _ in 0..2 {
        let at = in_3d(&h, [3.5, 2.0]);
        click_at(&mut h, at);
    }
    assert_eq!(h.state().selected, vec![id]);
    let yaw = h.state().cam.yaw;
    let (a, b) = (in_3d(&h, [3.0, 2.0]), in_3d(&h, [5.0, 5.0]));
    drag(&mut h, a, b);
    let (now, _) = box_of(&h, id);
    assert!((now[0] - lo[0] - 2.0).abs() < 0.15 && (now[1] - lo[1] - 3.0).abs() < 0.15, "{now:?}");
    assert_eq!(h.state().cam.yaw, yaw, "the view stays");
    assert!(h.state().view2d.lens.is_none());
}

#[test]
fn the_view_cube_turns_the_view_to_a_side() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().view3d = true;
    h.run_steps(4);
    click(&mut h, "Without perspective");
    let cube = h.get_by_label("View cube").rect();
    // Its middle, from above, is the top.
    h.state_mut().cam = crate::ui::model::view3d::Camera::look(0.0, 60.0);
    h.run_steps(2);
    click_at(&mut h, cube.center() + vec2(0.0, 8.0));
    h.run_steps(2);
    assert!((h.state().cam.tilt.to_degrees() - 90.0).abs() < 0.1, "the front, straight on: {:?}", h.state().cam);
    drag(&mut h, cube.center(), cube.center() + vec2(0.0, 12.0));
    assert!(h.state().cam.tilt.to_degrees() < 89.0, "dragged, it turns the view");
}

#[test]
fn a_3d_shape_is_made_at_once_and_pulled_by_its_handles() {
    let (mut h, _) = job_with_shape(Prim::Circle { c: [5.0, 5.0], r: 2.0 });
    click(&mut h, "3D Model");
    click(&mut h, "Smooth shape");
    h.state_mut().cam = crate::ui::model::view3d::Camera::look(-20.0, 60.0);
    h.run_steps(4);
    assert_eq!(h.state().doc.components.len(), 1);
    assert!(h.state().doc.components[0].shaping.is_some() && h.state().view3d);
    let tall = h.state().doc.components[0].height;
    let steps = h.state().undo.len();
    // Its round handle stands over its middle, on top of it: pulled up, it's higher.
    let a = h.state();
    let proj = crate::ui::model::view3d::Projection::new(a.cam, a.view_rect, a.doc.job.width, a.doc.job.height);
    let sunk = a.doc.machine.model_top(a.doc.job.thickness, a.model.as_ref().unwrap().max() as f64);
    let at = proj.project(5.0, 5.0, (tall - sunk) as f32) - vec2(0.0, crate::ui::model::shapeform::HEIGHT_OFF);
    drag(&mut h, at, at - vec2(0.0, 40.0));
    h.run_steps(3);
    let c = &h.state().doc.components[0];
    assert!(c.height > tall + 0.2, "{} then {}", tall, c.height);
    assert_eq!(h.state().undo.len(), steps + 1, "one step of undo");
    assert!((h.state().model.as_ref().unwrap().max() as f64 - c.height).abs() < 0.02, "the model follows");
    // The form says the same, and what's chosen there shows at once.
    click(&mut h, "Angular");
    h.run_steps(2);
    let c = &h.state().doc.components[0];
    assert!(c.profile == crate::model3d::relief::Profile::Angular && c.shaping.is_none());
    click(&mut h, "Undo");
    h.run_steps(2);
    assert!(h.state().doc.components[0].shaping.is_some(), "the form doesn't do it again");
}

#[test]
fn a_drawn_line_gives_a_3d_shape_its_section() {
    let (mut h, id) = job_with_shape(Prim::Circle { c: [5.0, 5.0], r: 2.0 });
    let line = h.state_mut().doc.add_vector(vec![crate::geom::Path::open(vec![[8.0, 1.0], [8.5, 2.0], [9.0, 1.5]])], Prim::Free);
    h.state_mut().selected = vec![id, line];
    h.run();
    click(&mut h, "3D Model");
    click(&mut h, "Own shape");
    let c = &h.state().doc.components[0];
    assert!(matches!(c.shaping.as_ref().unwrap().curve, Some(crate::model3d::shaping::Curve::Own(_))));
    assert_eq!(c.paths.len(), 1, "the line isn't part of the shape");
    assert!(h.state().doc.to_text().unwrap().starts_with("{\"format\":2,"));
}

#[test]
fn a_line_says_what_the_mouse_does_in_the_3d_view() {
    let (mut h, _) = job_with_shape(Prim::Rect { c: [4.0, 4.0], w: 3.0, h: 3.0, corner: 0.0 });
    h.state_mut().view3d = true;
    h.run();
    let says = |h: &Harness<'static, App>, keys: &str| h.state().live_help().iter().any(|(k, _)| *k == keys);
    assert!(says(&h, "Drag") && !says(&h, "Wheel button"));
    h.state_mut().shown.drawing3d = true;
    assert!(says(&h, "Wheel button"), "the left button draws: the view is turned by the wheel's");
    h.state_mut().shown.drawing3d = false;
    let mut h = two_components();
    h.state_mut().view3d = true;
    h.state_mut().selected_comp = Some(0);
    h.run();
    h.state_mut().open_replace_below();
    assert!(says(&h, "Drag the round handle"));
}
