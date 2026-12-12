//! Changing 3D shapes: the model tools, sculpting, levels, planes.

use super::*;

#[test]
fn the_model_tools_bake_outline_trim_and_scale_the_shapes() {
    let mut h = harness();
    h.state_mut().load_sample();
    h.run();
    let app = h.state_mut();
    let comps = app.work.doc.components.len();
    // A copy of what shows, the originals left as they are.
    app.component_from_visible_model();
    assert_eq!(app.work.doc.components.len(), comps + 1);
    assert!(app.work.doc.components.last().unwrap().surface.is_some());
    app.work.doc.components.last_mut().unwrap().visible = false;
    // The outline of the round shape, as a vector.
    app.work.selection.component = Some(1);
    let vectors = app.work.doc.vectors.len();
    app.boundary_around_component();
    assert_eq!(app.work.doc.vectors.len(), vectors + 1);
    let outline = app.work.doc.vectors.last().unwrap().paths.clone();
    let (lo, hi) = crate::geom::bbox(outline.iter()).unwrap();
    assert!((hi[0] - lo[0] - 4.4).abs() < 0.3, "about the disc's 4.4 across: {lo:?} {hi:?}");
    // Emptied outside a small square in its middle.
    let square = app.work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([5.0, 6.0], 1.0, 1.0, 0.0))], Prim::Free);
    app.work.selection.shapes = vec![square];
    app.work.selection.component = Some(1);
    app.reset_component(false);
    let grid = crate::model3d::relief::component_height(&app.work.doc.components[1], 10.0, 10.0, 40_000);
    assert!(grid.sample(5.0, 6.0) > 0.0, "kept inside");
    assert_eq!(grid.sample(4.0, 6.0), 0.0, "gone outside");
    // The whole model scaled to a new top.
    app.work.model_dirty = true;
    let top = app.model_top().unwrap();
    assert!(app.scale_model_height(top * 2.0));
    app.work.model_dirty = true;
    assert!((app.model_top().unwrap() - top * 2.0).abs() < 1e-3);
}

#[test]
fn a_component_is_smoothed_and_baked() {
    let mut h = harness();
    h.state_mut().load_sample();
    h.run();
    let app = h.state_mut();
    // The flat plaque: its sharp edge softens.
    app.work.selection.component = Some(0);
    let before = crate::model3d::relief::component_height(&app.work.doc.components[0], 10.0, 10.0, 40_000);
    assert!(app.smooth_component(crate::ui::model::modeltools::SmoothForm { blend: 1.0, keep_empty: true }));
    let after = crate::model3d::relief::component_height(&app.work.doc.components[0], 10.0, 10.0, 40_000);
    let near_edge = [0.62, 5.0];
    assert!(after.sample(near_edge[0], near_edge[1]) < before.sample(near_edge[0], near_edge[1]), "the rim comes down");
    assert!((after.sample(5.0, 5.0) - before.sample(5.0, 5.0)).abs() < 1e-3, "the middle stays");
    // Baking keeps the round shape as it is, as heights of its own.
    app.work.selection.component = Some(1);
    let round = crate::model3d::relief::component_height(&app.work.doc.components[1], 10.0, 10.0, 40_000);
    app.bake_component();
    assert!(app.work.doc.components[1].surface.is_some());
    let baked = crate::model3d::relief::component_height(&app.work.doc.components[1], 10.0, 10.0, 40_000);
    assert!((baked.sample(5.0, 6.0) - round.sample(5.0, 6.0)).abs() < 1e-3);
    // With nothing selected, it says so.
    app.work.selection.component = None;
    assert!(!app.smooth_component(Default::default()));
    assert!(app.work.notices.message.is_some());
}

#[test]
fn a_component_bends_inside_an_envelope() {
    let mut h = harness();
    h.state_mut().load_sample();
    h.run();
    let app = h.state_mut();
    app.work.selection.shapes.clear();
    app.work.selection.component = Some(1);
    app.start_xform(crate::ui::app::Xform::Distort);
    app.work.selection.component = Some(1);
    assert!(app.envelope_check(crate::ui::drawing::types::EnvelopeKind::BoundingBox).is_ok());
    let before = crate::model3d::relief::component_height(&app.work.doc.components[1], 10.0, 10.0, 40_000);
    assert!(app.apply_envelope(crate::ui::drawing::types::EnvelopeKind::BoundingBox));
    let same = crate::model3d::relief::component_height(&app.work.doc.components[1], 10.0, 10.0, 40_000);
    assert!((same.sample(5.0, 6.0) - before.sample(5.0, 6.0)).abs() < 0.02, "a new envelope leaves it where it was");
    // Pulling the top right corner out to the right: the disc reaches further that way.
    let corner = app.drawing.distort.envelope.as_ref().unwrap().corners[2];
    let far = [corner[0] + 2.0, corner[1]];
    assert_eq!(before.sample(far[0] - 0.6, corner[1] - 0.3), 0.0);
    app.move_envelope_corner(2, far);
    let bent = crate::model3d::relief::component_height(&app.work.doc.components[1], 10.0, 10.0, 40_000);
    let (lo, hi) = crate::geom::bbox(&app.work.doc.components[1].paths).unwrap();
    let (blo, bhi) = crate::geom::bbox(&crate::ui::model::modeltools::outline_of(&before)).unwrap();
    assert!(hi[0] > bhi[0] + 0.8, "wider at the top right: {hi:?} vs {bhi:?}");
    assert!((lo[0] - blo[0]).abs() < 0.1, "the left stays");
    assert!(bent.data.iter().cloned().fold(0.0f32, f32::max) > 0.0);
    app.bake_envelope();
    app.do_undo();
    let back = crate::model3d::relief::component_height(&app.work.doc.components[1], 10.0, 10.0, 40_000);
    assert!((back.sample(5.0, 6.0) - before.sample(5.0, 6.0)).abs() < 0.02, "undone in one step");
}

#[test]
fn the_model_is_sliced_into_hidden_components_and_boundaries() {
    let mut h = harness();
    h.state_mut().load_sample();
    h.run();
    let app = h.state_mut();
    let top = app.model_top().unwrap();
    // As thick as the model: nothing to slice.
    app.work.doc.job.set_thickness(top + 0.1);
    app.open_slice_model();
    assert!(app.model3d.model_tools.slice.is_none() && app.work.notices.message.take().is_some());
    app.work.doc.job.set_thickness(top / 2.5);
    app.open_slice_model();
    let form = app.model3d.model_tools.slice.clone().expect("the form opens");
    assert!(form.count >= 3 && !form.by_count);
    let (comps, layers) = (app.work.doc.components.len(), app.work.doc.layers.len());
    assert!(app.slice_model(form.clone()));
    let slices: Vec<_> = app.work.doc.components[comps..].iter().collect();
    assert_eq!(slices.len(), form.count, "one per slice");
    assert!(slices.iter().all(|c| !c.visible) && slices[0].name == "Slice 1");
    assert!(slices.iter().all(|c| c.height <= top / 2.5 + 1e-3), "none thicker than the material");
    assert!(app.work.doc.layers.len() > layers && app.work.doc.layers.iter().any(|l| l.name == "Slice 1"));
    app.do_undo();
    assert_eq!(app.work.doc.components.len(), comps);
    // By number: three slices of a third each.
    let three = crate::ui::model::modeltools::SliceForm { by_count: true, count: 3, boundaries: false, ..form };
    assert!(app.slice_model(three));
    assert_eq!(app.work.doc.components.len(), comps + 3);
}

#[test]
fn a_component_is_split_in_two_by_a_vector() {
    let mut h = harness();
    h.state_mut().load_sample();
    h.run();
    let app = h.state_mut();
    let comps = app.work.doc.components.len();
    let height = |app: &crate::ui::app::App, i: usize, at: [f64; 2]| {
        crate::model3d::relief::component_height(&app.work.doc.components[i], 10.0, 10.0, 40_000).sample(at[0], at[1])
    };
    let (left, right) = ([4.0, 6.0], [6.0, 6.0]);
    assert!(height(app, 1, left) > 0.0 && height(app, 1, right) > 0.0);
    // Without exactly one vector, it says how to choose.
    app.work.selection.component = Some(1);
    app.work.selection.shapes = Vec::new();
    app.split_component();
    assert!(app.work.notices.message.take().is_some());
    assert_eq!(app.work.doc.components.len(), comps);
    // A line that misses it makes nothing.
    let aside = app.work.doc.add_vector(vec![crate::geom::Path { pts: vec![[0.5, 0.5], [0.5, 9.5]], closed: false }], Prim::Free);
    app.work.selection.shapes = vec![aside];
    app.split_component();
    assert!(app.work.notices.message.take().is_some(), "not two areas");
    // An open line straight across the disc: a left part and a right one.
    let line = app.work.doc.add_vector(vec![crate::geom::Path { pts: vec![[5.0, 2.0], [5.0, 9.9]], closed: false }], Prim::Free);
    app.work.selection.shapes = vec![line];
    let before = height(app, 1, left);
    app.split_component();
    assert!(app.work.notices.message.is_none(), "{:?}", app.work.notices.message);
    assert_eq!(app.work.doc.components.len(), comps + 1);
    let (a, b) = (height(app, 1, left), height(app, 1, right));
    let (c, d) = (height(app, 2, left), height(app, 2, right));
    assert!((a > 0.0) != (b > 0.0) && (c > 0.0) != (d > 0.0) && (a > 0.0) != (c > 0.0), "{a} {b} {c} {d}");
    assert!((a.max(c) - before).abs() < 1e-3, "the heights stay");
    assert!(app.work.doc.components[2].name.ends_with("(2)"));
    // A closed square: what's inside, then the rest.
    let part = if a > 0.0 { 1 } else { 2 };
    let square = app.work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([4.0, 6.0], 0.8, 0.8, 0.0))], Prim::Free);
    app.work.selection.shapes = vec![square];
    app.work.selection.component = Some(part);
    app.split_component();
    assert_eq!(app.work.doc.components.len(), comps + 2);
    assert!(height(app, part, [4.0, 6.0]) > 0.0 && height(app, part, [3.2, 6.0]) == 0.0, "inside first");
    assert!(height(app, part + 1, [3.2, 6.0]) > 0.0 && height(app, part + 1, [4.0, 6.0]) == 0.0, "then outside");
    // Undone in one step.
    app.do_undo();
    assert_eq!(app.work.doc.components.len(), comps + 1);
}

/// With a component chosen and no shape, Up and Down move through the component list and
/// stop at its ends, and Delete takes the component away.
#[test]
fn component_list_takes_the_arrow_and_delete_keys() {
    let mut h = harness();
    h.state_mut().load_sample();
    h.state_mut().layout.left_tab = crate::ui::app::LeftTab::Modeling;
    h.state_mut().work.selection.shapes.clear();
    h.state_mut().work.selection.component = Some(0);
    h.run();
    let count = h.state().work.doc.components.len();
    assert!(count >= 2, "the sample has {count} components");
    h.key_press(egui::Key::ArrowDown);
    h.run();
    assert_eq!(h.state().work.selection.component, Some(1));
    h.key_press(egui::Key::ArrowUp);
    h.run();
    h.key_press(egui::Key::ArrowUp);
    h.run();
    assert_eq!(h.state().work.selection.component, Some(0), "it stops at the top");
    h.key_press(egui::Key::Delete);
    h.run();
    assert_eq!(h.state().work.doc.components.len(), count - 1);
    assert_eq!(h.state().work.selection.component, None);
}

/// Add Zero Plane puts a flat component under the whole model, so a dish cut after it goes
/// below zero and a 3D finishing toolpath then carves it into the material.
#[test]
fn a_zero_plane_lets_a_dish_go_into_the_material() {
    let mut h = job_with_square([5.0, 5.0]);
    let id = h.state().work.doc.vectors[0].id();
    h.state_mut().work.selection.shapes = vec![id];
    h.state_mut().open_shape_form(None);
    let crate::ui::app::LeftForm::Shape(mut f) = h.state().drawing.in_hand.form.clone() else { panic!("the shape form") };
    f.combine = crate::model3d::relief::Combine::Subtract;
    f.profile = crate::model3d::relief::Profile::Round;
    f.height = 0.25;
    h.state_mut().add_component(f);
    h.state_mut().refresh_model();
    assert!(h.state().work.model.as_ref().is_none_or(|m| m.data.iter().all(|v| *v == 0.0)), "nothing to cut into");
    h.state_mut().layout.left_tab = crate::ui::app::LeftTab::Modeling;
    h.state_mut().drawing.in_hand.form = LeftForm::None;
    h.run();
    click(&mut h, "Add Zero Plane");
    assert_eq!(h.state().work.doc.components[0].name, "Zero Plane");
    assert!(h.state().work.doc.components[0].whole);
    h.state_mut().refresh_model();
    let low = h.state().work.model.as_ref().unwrap().data.iter().cloned().fold(0.0f32, f32::min);
    assert!(low < -0.2, "the dish goes below zero: {low}");
    h.state_mut().do_undo();
    assert!(h.state().work.doc.components.iter().all(|c| c.name != "Zero Plane"), "one step to undo");
}

/// Create Textured Area Component repeats the chosen component inside the chosen closed shape,
/// as a new component, and hides the tile.
#[test]
fn a_component_repeats_inside_a_shape_as_a_texture() {
    let mut h = job_with_square([2.0, 2.0]);
    let id = h.state().work.doc.vectors[0].id();
    h.state_mut().work.selection.shapes = vec![id];
    h.state_mut().open_shape_form(None);
    let LeftForm::Shape(f) = h.state().drawing.in_hand.form.clone() else { panic!("the shape form") };
    h.state_mut().add_component(f);
    h.state_mut().drawing.in_hand.form = LeftForm::None;
    let bound = h
        .state_mut()
        .work
        .doc
        .add_vector(vec![crate::geom::Path::closed(vec![[1.0, 4.0], [9.0, 4.0], [9.0, 9.0], [1.0, 9.0]])], Prim::Free);
    h.state_mut().work.selection.shapes = vec![bound];
    h.state_mut().work.selection.component = Some(0);
    h.state_mut().open_texture_area();
    assert!(h.state().model3d.model_tools.texture.is_some());
    h.run();
    click(&mut h, "Apply");
    let cs = &h.state().work.doc.components;
    assert_eq!(cs.len(), 2);
    assert!(!cs[0].visible, "the tile is hidden");
    assert!(cs[1].name.starts_with("Texture Area"));
    h.state_mut().refresh_model();
    let m = h.state().work.model.clone().unwrap();
    assert_eq!(m.sample(5.0, 2.0), 0.0, "nothing outside the boundary");
    assert!((4..9).any(|y| m.sample(5.0, y as f64 + 0.5) > 0.0), "tiles inside it");
    assert!(h.state().model3d.model_tools.texture.is_none());
    h.state_mut().do_undo();
    assert_eq!(h.state().work.doc.components.len(), 1);
}

/// Sculpt Visible Model: the chosen component becomes heights, a stroke of Deposit raises it in
/// the model, each stroke is one undo step, and Close finishes.
#[test]
fn sculpting_raises_the_model_under_the_brush() {
    let mut h = job_with_square([5.0, 5.0]);
    let id = h.state().work.doc.vectors[0].id();
    h.state_mut().work.selection.shapes = vec![id];
    h.state_mut().open_shape_form(None);
    let LeftForm::Shape(f) = h.state().drawing.in_hand.form.clone() else { panic!("the shape form") };
    h.state_mut().add_component(f);
    h.state_mut().drawing.in_hand.form = LeftForm::None;
    h.state_mut().work.selection.component = Some(0);
    h.state_mut().refresh_model();
    let before = h.state().work.model.as_ref().unwrap().sample(5.0, 5.0);
    h.state_mut().open_sculpt();
    assert!(h.state().model3d.sculpt.is_some() && h.state().layout.view3d);
    h.state_mut().model3d.sculpt.as_mut().unwrap().tool = crate::ui::model::sculpt::SculptTool::Deposit;
    h.state_mut().sculpt_at([5.0, 5.0], true, false);
    h.state_mut().sculpt_at([5.1, 5.0], false, false);
    h.state_mut().refresh_model();
    let after = h.state().work.model.as_ref().unwrap().sample(5.0, 5.0);
    assert!(after > before + 1e-3, "{before} -> {after}");
    assert!(h.state().work.doc.components[0].surface.is_some(), "now heights of its own");
    h.state_mut().do_undo();
    h.state_mut().refresh_model();
    assert!((h.state().work.model.as_ref().unwrap().sample(5.0, 5.0) - before).abs() < 1e-3, "one undo step for the stroke");
    h.run();
    click(&mut h, "Close");
    assert!(h.state().model3d.sculpt.is_none());
}

/// The whole model sculpted at once: one component over the others, which are hidden.
#[test]
fn the_whole_model_is_sculpted() {
    let mut h = two_components();
    h.state_mut().sculpt_whole_model();
    h.run();
    let a = h.state();
    assert_eq!(a.model3d.sculpt.as_ref().map(|s| s.comp), Some(2));
    assert_eq!(a.work.doc.components.iter().map(|c| c.visible).collect::<Vec<_>>(), [false, false, true]);
    assert!((a.work.model.as_ref().unwrap().sample(7.0, 5.0) - 0.3).abs() < 1e-3);
    // The brush takes a component's shape.
    click(&mut h, "Brush presets");
    click(&mut h, "Build up gently");
    assert_eq!(h.state().model3d.sculpt.as_ref().unwrap().tool, crate::ui::model::sculpt::SculptTool::Deposit);
}

/// Emboss Component: the chosen component's heights become the shape of its slopes, at 10% of
/// its height at first, in one undo step.
#[test]
fn emboss_flattens_a_component() {
    let mut h = job_with_square([5.0, 5.0]);
    let id = h.state().work.doc.vectors[0].id();
    h.state_mut().work.selection.shapes = vec![id];
    h.state_mut().open_shape_form(None);
    let LeftForm::Shape(mut f) = h.state().drawing.in_hand.form.clone() else { panic!("the shape form") };
    f.profile = crate::model3d::relief::Profile::Round;
    h.state_mut().add_component(f);
    h.state_mut().drawing.in_hand.form = LeftForm::None;
    h.state_mut().work.selection.component = Some(0);
    h.state_mut().refresh_model();
    let tall = h.state().work.model.as_ref().unwrap().max();
    h.state_mut().open_emboss();
    h.run();
    click(&mut h, "Apply");
    assert!(h.state().model3d.model_tools.emboss.is_none());
    h.state_mut().refresh_model();
    let flat = h.state().work.model.as_ref().unwrap().max();
    assert!(flat < tall * 0.11 && flat > 0.0, "{tall} -> {flat}");
    h.state_mut().do_undo();
    h.state_mut().refresh_model();
    assert!((h.state().work.model.as_ref().unwrap().max() - tall).abs() < 1e-4);
}

#[test]
fn components_go_from_level_to_level_and_a_level_goes_with_its_own() {
    let mut h = two_components();
    h.state_mut().layout.view3d = true;
    click(&mut h, "Add a level");
    assert_eq!(h.state().work.doc.levels.len(), 2, "what was there makes the first");
    // Dragged onto the second level's line, then a copy back onto the first one's.
    let centre = |h: &Harness<'static, App>, label: &str| h.get_by_label(label).rect().center();
    let level = |h: &Harness<'static, App>, n: &str| {
        h.get_all_by_label(n).min_by(|a, b| a.rect().min.x.total_cmp(&b.rect().min.x)).unwrap().rect().center()
    };
    let (from, to) = (centre(&h, "Move Block 0"), level(&h, "Level 2"));
    drag(&mut h, from, to);
    h.run();
    let on = |h: &Harness<'static, App>| -> Vec<(String, u64)> {
        h.state().work.doc.components.iter().map(|c| (c.name.clone(), c.level.unwrap())).collect()
    };
    assert_eq!(on(&h), vec![("Block 1".to_string(), 0), ("Block 0".to_string(), 1)]);
    assert!(h.state().work.model.as_ref().unwrap().sample(3.0, 5.0) > 0.1);
    // Taken away with what's on it, then undone.
    let at = level(&h, "Level 2");
    right_click_at(&mut h, at);
    click(&mut h, "Delete the level and its components");
    h.run();
    assert_eq!(on(&h), vec![("Block 1".to_string(), 0)]);
    assert!(h.state().work.model.as_ref().unwrap().sample(3.0, 5.0) < 1e-6);
    click(&mut h, "Undo");
    assert_eq!((h.state().work.doc.components.len(), h.state().work.doc.levels.len()), (2, 2));
    let saved = h.state().work.doc.to_text().unwrap();
    assert!(saved.starts_with("{\"format\":2,"), "an older Burin would put it together wrong");
}

#[test]
fn a_level_is_clipped_to_a_shape() {
    let mut h = two_components();
    click(&mut h, "Add a level");
    let a = h.state_mut();
    let prim = Prim::Rect { c: [3.0, 5.0], w: 1.0, h: 1.0, corner: 0.0 };
    let id = a.work.doc.add_vector(prim.paths(), prim);
    a.work.selection.shapes = vec![id];
    a.layout.view3d = true;
    h.run();
    let at = h.get_by_label("Level 1").rect().center();
    right_click_at(&mut h, at);
    click(&mut h, "Clip it to the selected shapes");
    h.run();
    let height = |h: &Harness<'static, App>, x: f64| h.state().work.model.as_ref().unwrap().sample(x, 5.0);
    assert!(height(&h, 3.0) > 0.1 && height(&h, 4.0) < 1e-6 && height(&h, 7.0) < 1e-6);
    let at = h.get_by_label("Level 1").rect().center();
    right_click_at(&mut h, at);
    click(&mut h, "Stop clipping it");
    h.run();
    assert!(height(&h, 7.0) > 0.1);
}

/// Replace below: the plane's change shows at once, Cancel takes it back, OK is one step of undo.
#[test]
fn what_is_under_a_plane_is_replaced() {
    let mut h = two_components();
    h.state_mut().work.selection.component = Some(1);
    h.state_mut().open_replace_below();
    h.state_mut().model3d.replace_below.as_mut().unwrap().plane = 0.1;
    h.state_mut().replace_below_now();
    h.run();
    // Taller than the plane, it's all still there.
    let at = |h: &mut Harness<'static, App>, x: f64| {
        h.state_mut().refresh_model();
        h.state().work.model.as_ref().unwrap().sample(x, 5.0)
    };
    assert!((at(&mut h, 7.0) - 0.3).abs() < 1e-3);
    click(&mut h, "Another component");
    assert!((at(&mut h, 3.0) - 0.4).abs() < 1e-3, "the other one's shape twice, until OK");
    click(&mut h, "OK");
    assert!((at(&mut h, 3.0) - 0.2).abs() < 1e-3);
    assert!(!h.state().work.doc.components[0].visible && h.state().model3d.replace_below.is_none());
    h.state_mut().do_undo();
    assert!(h.state().work.doc.components[0].visible && h.state().work.doc.components[1].surface.is_none());
    // Taken back by Cancel, and the plane put where the model is double-clicked.
    h.state_mut().open_replace_below();
    h.run();
    let a = h.state();
    let proj =
        crate::ui::model::view3d::Projection::new(a.model3d.view.cam, a.layout.view_rect, a.work.doc.job.width(), a.work.doc.job.height());
    let top = 0.3 - a.model_sunk();
    let p = proj.project(7.0, 5.0, top as f32);
    let found = proj.meets(p, a.work.model.as_ref().unwrap(), a.model_sunk()).unwrap();
    assert!((found[0] - 7.0).abs() < 0.05 && (found[1] - 5.0).abs() < 0.05, "{found:?}");
    h.run();
    click(&mut h, "Cancel");
    assert!(h.state().work.doc.components[1].surface.is_none());
}
