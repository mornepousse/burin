//! Making 3D shapes: from a selection, a picture, rails, a spin, the carve.

use super::*;

#[test]
fn modeling_tab_makes_a_shape_visible_in_3d() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle([5.0, 5.0], 2.0))], Prim::Free);
    h.state_mut().work.select_all();
    h.run();
    click(&mut h, "3D Model");
    click(&mut h, "Create shape from selection");
    click(&mut h, "Apply");
    assert_eq!(h.state().work.doc.components.len(), 1);
    assert!(h.state().layout.view3d);
    h.run();
    assert!(h.state().work.model.is_some());
}

#[test]
fn a_relief_form_goes_from_picture_to_3d_shape() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let img = crate::project::pictures::Image { w: 4, h: 4, rgba: std::sync::Arc::new(vec![200; 64]) };
    h.state_mut().open_relief_picture("wood.png".into(), &img);
    h.run();
    h.get_by_label("Dark is high (lithophane)");
    click(&mut h, "Apply");
    assert_eq!(h.state().work.doc.components.len(), 1);
    assert!(h.state().layout.view3d);
    assert!(matches!(h.state().drawing.in_hand.form, LeftForm::None));
}

#[test]
fn closing_the_relief_form_adds_nothing() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let img = crate::project::pictures::Image { w: 4, h: 4, rgba: std::sync::Arc::new(vec![200; 64]) };
    h.state_mut().open_relief_picture("wood.png".into(), &img);
    h.run();
    click(&mut h, "Close");
    assert!(h.state().work.doc.components.is_empty());
    assert!(matches!(h.state().drawing.in_hand.form, LeftForm::None));
}

#[test]
fn a_vector_is_spun_into_a_component() {
    let mut h = job_with_square([5.0, 5.0]);
    let app = h.state_mut();
    let arc = app.work.doc.add_vector(vec![crate::geom::Path { pts: vec![[2.0, 2.0], [3.0, 2.4], [4.0, 2.0]], closed: false }], Prim::Free);
    app.work.selection.shapes = vec![arc];
    app.open_turn_spin();
    assert!(app.model3d.model_tools.turn.is_some());
    let form = crate::ui::model::modeltools::TurnForm { turn: false, scale_to_height: true, height: 0.3 };
    let comps = app.work.doc.components.len();
    assert!(app.turn_spin(form));
    assert_eq!(app.work.doc.components.len(), comps + 1);
    let c = app.work.doc.components.last().unwrap();
    assert!((c.height - 0.3).abs() < 1e-3, "scaled to the height asked: {}", c.height);
    app.work.selection.shapes.clear();
    assert!(!app.turn_spin(form));
    assert!(app.work.notices.message.is_some());
}

#[test]
fn draft_is_added_as_a_new_component() {
    let mut h = harness();
    h.state_mut().load_sample();
    h.run();
    let app = h.state_mut();
    app.open_draft_model();
    assert_eq!(app.model3d.model_tools.draft, Some(crate::ui::model::modeltools::DRAFT_ANGLE));
    let comps = app.work.doc.components.len();
    assert!(app.draft_model(20.0));
    assert_eq!(app.work.doc.components.len(), comps + 1);
    assert_eq!(app.work.doc.components.last().unwrap().name, "Model With 20.0° Draft");
    assert_eq!(app.model3d.model_tools.last_draft, Some(20.0));
    app.do_undo();
    assert_eq!(app.work.doc.components.len(), comps);
    app.work.doc.components.clear();
    app.work.model_dirty = true;
    app.model3d.model_tools.draft = None;
    app.open_draft_model();
    assert!(app.model3d.model_tools.draft.is_none() && app.work.notices.message.is_some());
}

#[test]
fn a_component_is_made_from_the_carve_preview() {
    let mut h = harness();
    h.state_mut().load_sample();
    h.run();
    let app = h.state_mut();
    app.work.doc.components.clear();
    app.work.model_dirty = true;
    assert!(!app.component_from_preview(), "no preview yet");
    assert!(app.work.notices.message.take().is_some());
    let j = app.work.doc.job.clone();
    let mut sim = crate::model3d::relief::Sim::new(j.width(), j.height(), j.thickness(), 40_000);
    let g = &mut sim.grid;
    for iy in 0..g.ny {
        for ix in 0..g.nx {
            let (x, y) = (ix as f64 * g.cell, iy as f64 * g.cell);
            if (2.0..=4.0).contains(&x) && (2.0..=4.0).contains(&y) {
                g.data[iy * g.nx + ix] = -0.3;
            }
        }
    }
    app.model3d.view.carve.sim = Some(sim);
    // The model's zero at the material's top: everything carved is below it.
    app.work.doc.machine = app.work.doc.machine.with_gap_below(None).with_gap_above(0.0);
    assert!(!app.component_from_preview());
    assert!(app.work.notices.message.take().is_some());
    // Its zero 0.1 above the bottom: the pocket floor stands 0.1 above it, the uncut top is left out.
    app.work.doc.machine = app.work.doc.machine.with_gap_below(Some(0.1));
    assert!(app.component_from_preview());
    let c = app.work.doc.components.last().unwrap();
    assert_eq!(c.name, "Toolpath Preview");
    let grid = crate::model3d::relief::component_height(c, j.width(), j.height(), 40_000);
    assert!((grid.sample(3.0, 3.0) - 0.1).abs() < 1e-3, "{}", grid.sample(3.0, 3.0));
    assert_eq!(grid.sample(7.0, 7.0), 0.0, "uncut, with no model: nothing");
}

#[test]
fn an_offset_model_is_added_as_a_new_component() {
    let mut h = harness();
    h.state_mut().load_sample();
    h.run();
    let app = h.state_mut();
    let comps = app.work.doc.components.len();
    app.open_offset_model();
    assert_eq!(
        app.model3d.model_tools.offset.map(|f| f.distance),
        Some(crate::ui::model::modeltools::OFFSET_DISTANCE_INCH),
        "inches at first"
    );
    assert!(!app.offset_model(2.0), "more than 10% of 10 inches");
    assert!(app.work.notices.message.take().unwrap().contains("10%"));
    let top = app.model_top().unwrap();
    assert!(app.offset_model(0.125));
    assert_eq!(app.work.doc.components.len(), comps + 1);
    let c = app.work.doc.components.last().unwrap();
    assert_eq!(c.name, "Model With 0.125 Offset");
    assert!((c.height - (top + 0.125)).abs() < 0.01, "{} {}", c.height, top);
    app.work.model_dirty = true;
    assert!((app.model_top().unwrap() - (top + 0.125)).abs() < 0.01, "it shows above the rest");
    app.do_undo();
    assert_eq!(app.work.doc.components.len(), comps);
    app.work.doc.components.clear();
    app.work.model_dirty = true;
    app.model3d.model_tools.offset = None;
    app.open_offset_model();
    assert!(app.model3d.model_tools.offset.is_none() && app.work.notices.message.is_some(), "nothing to offset");
}

/// Two Rail Sweep: the first two chosen shapes are the rails, the open ones after them the cross
/// sections, and Apply makes a component between the rails.
#[test]
fn two_rails_and_a_section_make_a_component() {
    let mut h = job_with_square([5.0, 5.0]);
    let a = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::open(vec![[1.0, 2.0], [9.0, 2.0]])], Prim::Free);
    let b = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::open(vec![[1.0, 4.0], [9.0, 4.0]])], Prim::Free);
    let arch = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::open(vec![[0.0, 0.0], [0.5, 0.3], [1.0, 0.0]])], Prim::Free);
    h.state_mut().work.selection.shapes = vec![a, b, arch];
    h.state_mut().open_two_rail_sweep();
    let form = h.state().model3d.model_tools.sweep.clone().unwrap();
    assert_eq!(form.rails, vec![a, b]);
    assert_eq!(form.sections, vec![arch]);
    assert!(form.scale_with_width && form.between_spans && !form.fill_centre && !form.exact_height, "the starting choices");
    h.run();
    click(&mut h, "Apply");
    assert_eq!(h.state().work.doc.components.len(), 1);
    h.state_mut().refresh_model();
    let m = h.state().work.model.clone().unwrap();
    assert!(m.sample(5.0, 3.0) > 0.4, "the arch scaled to the 2 between the rails: {}", m.sample(5.0, 3.0));
    assert_eq!(m.sample(5.0, 6.0), 0.0);
}

/// Extrude and Weave: the rails chosen first, the open cross section last, and Apply makes a
/// component along the rails, with the usual starting choices.
#[test]
fn a_section_extruded_along_a_rail_makes_a_component() {
    let mut h = job_with_square([5.0, 5.0]);
    let rail = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::open(vec![[1.0, 2.0], [9.0, 2.0]])], Prim::Free);
    let bump = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::open(vec![[0.0, 0.0], [0.5, 0.3], [1.0, 0.0]])], Prim::Free);
    h.state_mut().work.selection.shapes = vec![rail, bump];
    h.state_mut().open_extrude();
    let form = h.state().model3d.model_tools.extrude.clone().unwrap();
    assert_eq!((form.rails.clone(), form.sections.clone()), (vec![rail], vec![bump]));
    assert!(form.sharp_corners && !form.weave && (form.under - 0.7).abs() < 1e-9 && (form.over - 1.3).abs() < 1e-9);
    h.run();
    click(&mut h, "Apply");
    assert_eq!(h.state().work.doc.components.len(), 1);
    h.state_mut().refresh_model();
    assert!(h.state().work.model.as_ref().unwrap().sample(5.0, 2.0) > 0.25);
}

/// Extrude and Weave checks the rails first, then the cross section, with its own
/// messages, and makes one rail of every path of a chosen vector.
#[test]
fn extrude_checks_rails_then_section_and_uses_every_path() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().extrude(&crate::model3d::sweep::ExtrudeForm::default());
    assert!(h.state().work.notices.message.as_deref().unwrap().contains("rails"));
    let two = h.state_mut().work.doc.add_vector(
        vec![crate::geom::Path::open(vec![[1.0, 2.0], [9.0, 2.0]]), crate::geom::Path::open(vec![[1.0, 8.0], [9.0, 8.0]])],
        Prim::Free,
    );
    let form = crate::model3d::sweep::ExtrudeForm { rails: vec![two], ..Default::default() };
    assert!(!h.state_mut().extrude(&form));
    assert!(h.state().work.notices.message.as_deref().unwrap().contains("cross section"));
    let bump = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::open(vec![[0.0, 0.0], [0.5, 0.3], [1.0, 0.0]])], Prim::Free);
    assert!(h.state_mut().extrude(&crate::model3d::sweep::ExtrudeForm { sections: vec![bump], ..form }));
    h.state_mut().refresh_model();
    let m = h.state().work.model.as_ref().unwrap();
    assert!(m.sample(5.0, 2.0) > 0.25 && m.sample(5.0, 8.0) > 0.25, "both paths carry the section");
}

/// Extrude and Weave with no cross section uses the chosen component, repeated along the rail.
#[test]
fn the_chosen_component_is_extruded_along_a_rail() {
    let mut h = job_with_square([5.0, 5.0]);
    let bead = h.state().work.doc.components.len();
    h.state_mut().work.doc.components.push(crate::model3d::relief::Component {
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
    let rail = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::open(vec![[1.0, 2.0], [9.0, 2.0]])], Prim::Free);
    h.state_mut().work.selection.shapes = vec![rail];
    h.state_mut().open_extrude();
    h.state_mut().work.selection.component = Some(bead);
    h.run();
    click(&mut h, "Apply");
    assert_eq!(h.state().work.doc.components.len(), bead + 2);
    h.state_mut().refresh_model();
    let m = h.state().work.model.as_ref().unwrap();
    let top = (0..80).map(|k| m.sample(1.0 + k as f64 * 0.1, 2.0)).fold(0.0f32, f32::max);
    assert!(top > 0.2, "{top}");
}

/// Two Rail Sweep takes rails in left and right pairs, and sweeps each pair
/// with the same cross section; an odd number of rails is refused.
#[test]
fn two_rail_sweep_sweeps_every_pair_of_rails() {
    let mut h = job_with_square([5.0, 5.0]);
    let line = |h: &mut Harness<'static, App>, a: [f64; 2], b: [f64; 2]| {
        h.state_mut().work.doc.add_vector(vec![crate::geom::Path::open(vec![a, b])], Prim::Free)
    };
    let (l1, r1) = (line(&mut h, [1.0, 1.0], [9.0, 1.0]), line(&mut h, [1.0, 2.0], [9.0, 2.0]));
    let (l2, r2) = (line(&mut h, [1.0, 7.0], [9.0, 7.0]), line(&mut h, [1.0, 8.0], [9.0, 8.0]));
    let section = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::open(vec![[0.0, 0.0], [0.5, 0.3], [1.0, 0.0]])], Prim::Free);
    let mut form = crate::model3d::sweep::SweepForm { rails: vec![l1, r1, l2], sections: vec![section], ..Default::default() };
    assert!(!h.state_mut().two_rail_sweep(&form));
    assert!(h.state().work.notices.message.as_deref().unwrap().contains("pairs"));
    form.rails.push(r2);
    assert!(h.state_mut().two_rail_sweep(&form));
    h.state_mut().refresh_model();
    let m = h.state().work.model.as_ref().unwrap();
    assert!(m.sample(5.0, 1.5) > 0.1 && m.sample(5.0, 7.5) > 0.1, "both pairs swept");
    assert!(m.sample(5.0, 4.5) < 0.05, "nothing between the pairs");
}

/// Create Vector Texture, as the person asked: wavy lines across the
/// material (or the chosen shapes), shown while the settings change, made on a named layer.
#[test]
fn a_vector_texture_fills_the_material_or_the_chosen_shape() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().work.selection.shapes.clear();
    h.state_mut().start_xform(crate::ui::app::Xform::WaveTexture);
    h.run();
    let shown = h.state().drawing.in_hand.wave_preview.as_ref().map_or(0, |p| p.1.len());
    assert!(shown > 10, "the lines show before anything is made: {shown}");
    if let crate::ui::app::LeftForm::Xform(f) = &mut h.state_mut().drawing.in_hand.form {
        f.wave_layer = true;
        f.wave_layer_name = "Waves".into();
    }
    let before = h.state().work.doc.vectors.len();
    h.state_mut().apply_xform();
    let a = h.state();
    assert_eq!(a.work.doc.vectors.len(), before + 1);
    let made = a.work.doc.vectors.last().unwrap();
    assert!(made.paths.len() > 10 && made.paths.iter().all(|p| !p.closed));
    assert_eq!(a.work.doc.layers[made.layer].name, "Waves");
    let (lo, hi) = crate::geom::bbox(&made.paths).unwrap();
    assert!(lo[0] >= -1e-6 && lo[1] >= -1e-6 && hi[0] <= a.work.doc.job.width() + 1e-6 && hi[1] <= a.work.doc.job.height() + 1e-6);
}

#[test]
fn a_3d_shape_is_made_at_once_and_pulled_by_its_handles() {
    let (mut h, _) = job_with_shape(Prim::Circle { c: [5.0, 5.0], r: 2.0 });
    click(&mut h, "3D Model");
    click(&mut h, "Smooth shape");
    h.state_mut().model3d.view.cam = crate::ui::model::view3d::Camera::look(-20.0, 60.0);
    h.run_steps(4);
    assert_eq!(h.state().work.doc.components.len(), 1);
    assert!(h.state().work.doc.components[0].shaping.is_some() && h.state().layout.view3d);
    let tall = h.state().work.doc.components[0].height;
    let steps = h.state().work.undo.len();
    // Its round handle stands over its middle, on top of it: pulled up, it's higher.
    let a = h.state();
    let proj =
        crate::ui::model::view3d::Projection::new(a.model3d.view.cam, a.layout.view_rect, a.work.doc.job.width(), a.work.doc.job.height());
    let sunk = a.work.doc.machine.model_top(a.work.doc.job.thickness(), a.work.model.as_ref().unwrap().max() as f64);
    let at = proj.project(5.0, 5.0, (tall - sunk) as f32) - vec2(0.0, crate::ui::model::shapeform::HEIGHT_OFF);
    drag(&mut h, at, at - vec2(0.0, 40.0));
    h.run_steps(3);
    let c = &h.state().work.doc.components[0];
    assert!(c.height > tall + 0.2, "{} then {}", tall, c.height);
    assert_eq!(h.state().work.undo.len(), steps + 1, "one step of undo");
    assert!((h.state().work.model.as_ref().unwrap().max() as f64 - c.height).abs() < 0.02, "the model follows");
    // The form says the same, and what's chosen there shows at once.
    click(&mut h, "Angular");
    h.run_steps(2);
    let c = &h.state().work.doc.components[0];
    assert!(c.profile == crate::model3d::relief::Profile::Angular && c.shaping.is_none());
    click(&mut h, "Undo");
    h.run_steps(2);
    assert!(h.state().work.doc.components[0].shaping.is_some(), "the form doesn't do it again");
}

#[test]
fn a_drawn_line_gives_a_3d_shape_its_section() {
    let (mut h, id) = job_with_shape(Prim::Circle { c: [5.0, 5.0], r: 2.0 });
    let line = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::open(vec![[8.0, 1.0], [8.5, 2.0], [9.0, 1.5]])], Prim::Free);
    h.state_mut().work.selection.shapes = vec![id, line];
    h.run();
    click(&mut h, "3D Model");
    click(&mut h, "Own shape");
    let c = &h.state().work.doc.components[0];
    assert!(matches!(c.shaping.as_ref().unwrap().curve, Some(crate::model3d::shaping::Curve::Own(_))));
    assert_eq!(c.paths.len(), 1, "the line isn't part of the shape");
    assert!(h.state().work.doc.to_text().unwrap().starts_with("{\"format\":2,"));
}
