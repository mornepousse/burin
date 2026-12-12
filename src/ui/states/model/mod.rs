//! The screens of the 3D model: its components, textures and the carved preview.

use super::samples::{self, demo_picture, invented_picture};
use crate::project::Prim;
use crate::ui::model::{boardpicture, complist, modeltools};
use crate::ui::*;
use crate::{cam, export, formula, geom, model3d};
use app::{LeftForm, RightMode};

mod carved;
mod photo;

pub(super) use carved::{carved, drawmoves, open_carved_job, sample3d, shadows, sharp3d, sharp3dfar, tabs, tabs_before, toodeep};
pub(super) use photo::{engraving, engraving3d, lithophane3d, painted3d, photo, photo3d, plies3d};

pub(super) fn smooth(app: &mut App) {
    app.load_sample();
    app.work.selection.component = Some(0);
    app.model3d.model_tools.smooth = Some(model::modeltools::SmoothForm::default());
    app.layout.view3d = false;
}

pub(super) fn modelimport(app: &mut App) {
    app.new_file();
    // Two steps of stairs, the second apart from the first.
    let step = |x: f64, high: f64| model3d::relief::Component {
        paths: vec![geom::Path::closed(geom::rect([x, 5.0], 3.0, 6.0, 0.0))],
        height: high,
        ..Default::default()
    };
    let grid = model3d::relief::compose(&[step(2.5, 0.5), step(7.0, 1.0)], 10.0, 10.0, 10_000)
        .unwrap_or_else(|| model3d::relief::Grid::new(1.0, 1.0, 4, 0.0));
    if let Err(why) =
        app.drawing.in_hand.form.open_model_bytes(&mut app.work, &mut app.layout, "escalier.stl".into(), &export::stl_bytes(&grid, 20_000))
    {
        app.work.notices.message = Some(why);
    }
}

pub(super) fn boardpicture(app: &mut App) {
    app.load_sample();
    let file = super::samples::sample_folder("photo").join("sample.png");
    let _ = invented_picture().save(&file);
    let _ = boardpicture::look_like_picture(&mut app.work, &file, true);
    if let Some(p) = &mut app.work.doc.job.picture {
        p.wide = 3.0;
    }
    for t in &mut app.work.doc.toolpaths {
        t.visible = false;
    }
}

pub(super) fn replacebelow(app: &mut App) {
    app.load_sample();
    app.work.selection.component = Some(0);
    app.model3d.refresh_model(&mut app.work);
    app.layout.left_tab = crate::ui::app::LeftTab::Modeling;
    app.model3d.open_replace_below(&mut app.work, &mut app.layout);
}

pub(super) fn modeltrim(app: &mut App) {
    app.load_sample();
    let cut = app.work.doc.add_vector(vec![geom::Path::closed(geom::rect([6.2, 6.0], 2.4, 5.0, 0.0))], Prim::Free);
    app.work.selection.shapes = vec![cut];
    app.work.selection.component = Some(1);
    modeltools::reset_component(&mut app.work, true);
    app.work.selection.component = Some(1);
    modeltools::boundary_around_component(&mut app.work);
    app.layout.view3d = false;
}

pub(super) fn extrude(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    // Two loops crossing each other, woven, with a rounded cross section.
    let a = app.work.doc.add_vector(vec![geom::Path::closed(geom::circle([4.0, 5.0], 2.5))], Prim::Free);
    let b = app.work.doc.add_vector(vec![geom::Path::closed(geom::circle([6.0, 5.0], 2.5))], Prim::Free);
    let section = app.work.doc.add_vector(
        vec![geom::Path::open(
            (0..=16)
                .map(|k| {
                    let u = k as f64 / 16.0;
                    [1.0 + u * 0.6, 9.0 + 0.2 * (std::f64::consts::PI * u).sin()]
                })
                .collect(),
        )],
        Prim::Free,
    );
    app.work.selection.shapes = vec![a, b, section];
    app.model3d.model_tools.open_extrude(&app.work);
    if let Some(mut f) = app.model3d.model_tools.extrude.clone() {
        f.weave = true;
        app.model3d.extrude(&mut app.work, &f);
        app.model3d.model_tools.extrude = Some(f);
    }
    app.work.selection.shapes.clear();
    app.layout.left_tab = app::LeftTab::Modeling;
    app.layout.view3d = true;
    app.model3d.view.cam =
        model::view3d::Camera { yaw: 25f32.to_radians(), tilt: 45f32.to_radians(), zoom: 1.4, pan: egui::Vec2::ZERO, flat: false };
}

/// Drawing in the 3D view, seen without perspective.
pub(super) fn draw_in_3d(app: &mut App) {
    app.load_sample();
    app.layout.view3d = true;
    app.layout.shown.drawing3d = true;
    app.layout.shown.flat = true;
    app.machining.right = RightMode::List;
    app.work.doc.guides.push(crate::project::Guide::straight(true, 2.0));
    app.work.selection.shapes = app.work.doc.vectors.first().map(|v| v.id()).into_iter().collect();
    app.work.selection.handles_on = Some(app.work.selection.shapes.clone());
    app.work.doc.toolpaths.clear();
}

/// The 3D model on two levels, the second clipped to a ring.
pub(super) fn model_levels(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    app.layout.screen = app::Screen::Work;
    app.layout.left_tab = app::LeftTab::Modeling;
    app.layout.view3d = true;
    let block = |name: &str, x: f64, w: f64, profile| model3d::relief::Component {
        name: name.into(),
        paths: vec![geom::Path::closed(geom::rect([x, 5.0], w, 6.0, 0.0))],
        profile,
        height: 0.2,
        ..Default::default()
    };
    app.work.doc.components = vec![block("Plaque", 5.0, 8.0, model3d::relief::Profile::Flat)];
    complist::add_level(&mut app.work);
    app.work.doc.components.push(block("Tuile", 3.0, 3.0, model3d::relief::Profile::Round));
    app.work.doc.components.push(block("Tuile 2", 7.0, 3.0, model3d::relief::Profile::Round));
    app.work.doc.put_on_levels();
    let ring = vec![geom::Path::closed(geom::circle([5.0, 5.0], 2.8)), geom::Path::closed(geom::circle([5.0, 5.0], 1.0))];
    app.work.doc.levels[1].clip = Some(model3d::levels::Clip { shapes: vec![], paths: ring });
    app.work.selection.component = Some(1);
    app.work.model_dirty = true;
}

pub(super) fn extrudecomp(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    // A rounded bead, used as the cross section and repeated along a wave.
    app.work.doc.components.push(model3d::relief::Component {
        name: "Bead".into(),
        paths: vec![geom::Path::closed(geom::circle([1.0, 9.0], 0.45))],
        profile: model3d::relief::Profile::Round,
        height: 0.35,
        base: 0.0,
        combine: model3d::relief::Combine::Add,
        visible: false,
        surface: None,
        whole: false,
        ..Default::default()
    });
    let wave = app.work.doc.add_vector(
        vec![geom::Path::open(
            (0..=60)
                .map(|k| {
                    let u = k as f64 / 60.0;
                    [1.5 + u * 7.0, 5.0 + 1.6 * (std::f64::consts::TAU * u).sin()]
                })
                .collect(),
        )],
        Prim::Free,
    );
    app.work.selection.shapes = vec![wave];
    app.model3d.model_tools.open_extrude(&app.work);
    app.work.selection.component = Some(0);
    if let Some(f) = app.model3d.model_tools.extrude.clone() {
        app.model3d.extrude(&mut app.work, &f);
        app.model3d.model_tools.extrude = Some(f);
    }
    app.work.selection.shapes.clear();
    app.layout.left_tab = app::LeftTab::Modeling;
    app.layout.view3d = true;
    app.model3d.view.cam =
        model::view3d::Camera { yaw: 25f32.to_radians(), tilt: 45f32.to_radians(), zoom: 1.4, pan: egui::Vec2::ZERO, flat: false };
}

pub(super) fn emboss(app: &mut App) {
    app.load_sample();
    app.drawing.in_hand.form = LeftForm::None;
    app.work.selection.shapes.clear();
    let n = app.work.doc.components.len();
    for i in 0..n {
        app.work.selection.component = Some(i);
        app.model3d.emboss_component(&mut app.work, model::modeltools::EmbossForm { scale: 0.3, smoothness: 0.2 });
    }
    app.layout.left_tab = app::LeftTab::Modeling;
    app.model3d.view.reset_preview();
    app.layout.shown.toolpaths = false;
    app.layout.view3d = true;
    app.machining.right_open = false;
    app.model3d.view.cam =
        model::view3d::Camera { yaw: 25f32.to_radians(), tilt: 50f32.to_radians(), zoom: 1.3, pan: egui::Vec2::ZERO, flat: false };
}

pub(super) fn sculpt(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    let disc = app.work.doc.add_vector(vec![geom::Path::closed(geom::circle([5.0, 5.0], 3.5))], Prim::Free);
    app.work.selection.shapes = vec![disc];
    app.drawing.in_hand.form.open_shape_form(&app.work, &mut app.layout, None);
    if let LeftForm::Shape(mut f) = app.drawing.in_hand.form.clone() {
        f.profile = model3d::relief::Profile::Round;
        f.height = 0.3;
        app.model3d.add_component(&mut app.work, &mut app.layout, f);
    }
    app.drawing.in_hand.form = LeftForm::None;
    app.work.selection.shapes.clear();
    app.work.selection.component = Some(0);
    app.model3d.open_sculpt(&mut app.work, &mut app.layout);
    // A ridge deposited across, and a dent removed beside it.
    if let Some(s) = app.model3d.sculpt.as_mut() {
        s.tool = model::sculpt::SculptTool::Deposit;
        s.strength = 1.0;
        s.diameter = 1.0;
    }
    for k in 0..30 {
        app.model3d.sculpt_at(&mut app.work, [3.0 + k as f64 * 0.13, 5.6], k == 0, false);
    }
    if let Some(s) = app.model3d.sculpt.as_mut() {
        s.tool = model::sculpt::SculptTool::Remove;
    }
    for _ in 0..8 {
        app.model3d.sculpt_at(&mut app.work, [5.5, 3.8], true, false);
    }
    if let Some(s) = app.model3d.sculpt.as_mut() {
        s.tool = model::sculpt::SculptTool::Smooth;
    }
    app.model3d.view.cam =
        model::view3d::Camera { yaw: 25f32.to_radians(), tilt: 45f32.to_radians(), zoom: 1.4, pan: egui::Vec2::ZERO, flat: false };
}

pub(super) fn relief(app: &mut App) {
    relief_form(app);
}

pub(super) fn relief3d(app: &mut App) {
    relief_form(app);
    if let LeftForm::Relief(f) = app.drawing.in_hand.form.clone() {
        app.apply_relief(&f);
    }
}

/// The form that makes a relief of the sample picture.
fn relief_form(app: &mut App) {
    app.new_file();
    app.confirm_job();
    app.drawing.in_hand.form.open_relief_picture(&app.work.doc.job, &mut app.layout, "sample.png".into(), &demo_picture());
}

pub(super) fn flute(app: &mut App) {
    op_on_slanted_line(app, cam::toolpath::OpKind::Flute);
}

pub(super) fn chamfer(app: &mut App) {
    op_on_slanted_line(app, cam::toolpath::OpKind::Chamfer);
}

/// A slanted line selected, the form of a toolpath of this kind open on it.
fn op_on_slanted_line(app: &mut App, kind: cam::toolpath::OpKind) {
    app.new_file();
    app.confirm_job();
    let line = geom::Path::open(vec![[2.0, 2.0], [8.0, 8.0]]);
    let shape = app.work.doc.add_vector(vec![line], Prim::Free);
    app.work.selection.shapes = vec![shape];
    app.machining.start_op(&mut app.work, &mut app.drawing.pictures, kind);
}

/// Thread milling round a half inch hole.
pub(super) fn thread(app: &mut App) {
    app.new_file();
    app.confirm_job();
    let hole = app.work.doc.add_vector(vec![geom::Path::closed(geom::circle([5.0, 5.0], 0.25))], Prim::Circle { c: [5.0, 5.0], r: 0.25 });
    app.work.selection.shapes = vec![hole];
    app.machining.start_op(&mut app.work, &mut app.drawing.pictures, cam::toolpath::OpKind::Thread);
}

/// A moulding with its profile picked first and its rail last: the profile is found anyway,
/// and the strip the rail carves shows on the drawing.
pub(super) fn moulding(app: &mut App) {
    app.new_file();
    app.confirm_job();
    let (w, h) = (app.work.doc.job.width(), app.work.doc.job.height());
    let profile = geom::Path::open(vec![[w * 0.08, h * 0.12], [w * 0.1, h * 0.17], [w * 0.13, h * 0.19], [w * 0.16, h * 0.2]]);
    let rail = geom::Path::closed(geom::rect([w * 0.55, h * 0.55], w * 0.55, h * 0.5, 0.0));
    let a = app.work.doc.add_vector(vec![profile], Prim::Free);
    let b = app.work.doc.add_vector(vec![rail], Prim::Free);
    app.work.selection.shapes = vec![a, b];
    app.machining.start_op(&mut app.work, &mut app.drawing.pictures, cam::toolpath::OpKind::Moulding);
}

pub(super) fn model(app: &mut App) {
    app.load_sample();
    app.machining.right_open = true;
    app.machining.right = RightMode::List;
    app.layout.view3d = true;
}

pub(super) fn wavetexture(app: &mut App) {
    app.new_file();
    app.work.doc.job.units = crate::project::Units::Mm;
    app.work.doc.job.set_width(400.0);
    app.work.doc.job.set_height(300.0);
    app.work.doc.job.set_thickness(18.0);
    app.work.doc.add_vector(vec![geom::Path::closed(geom::rect([160.0, 160.0], 110.0, 90.0, 0.0))], crate::project::Prim::Free);
    app.drawing.in_hand.start_xform(&app.work, &mut app.layout, app::Xform::WaveTexture);
    app.work.selection.shapes.clear();
}

pub(super) fn texture(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    let star = app.work.doc.add_vector(vec![geom::Path::closed(geom::circle([1.0, 1.0], 0.8))], Prim::Free);
    app.work.selection.shapes = vec![star];
    app.drawing.in_hand.form.open_shape_form(&app.work, &mut app.layout, None);
    if let LeftForm::Shape(mut f) = app.drawing.in_hand.form.clone() {
        f.profile = model3d::relief::Profile::Round;
        f.height = 0.2;
        app.model3d.add_component(&mut app.work, &mut app.layout, f);
    }
    app.drawing.in_hand.form = LeftForm::None;
    let bound = app.work.doc.add_vector(vec![geom::Path::closed(geom::circle([5.0, 5.0], 4.5))], Prim::Free);
    app.work.selection.shapes = vec![bound];
    app.work.selection.component = Some(0);
    app.model3d.texture_area(&mut app.work, model::modeltools::TextureForm { spacing: [10.0, 10.0], shift: [50.0, 0.0], mirror: [0; 4] });
    app.work.selection.shapes.clear();
    app.layout.left_tab = app::LeftTab::Modeling;
    app.layout.view3d = true;
}

pub(super) fn zeroplane(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    samples::circle(app);
    app.drawing.in_hand.form.open_shape_form(&app.work, &mut app.layout, None);
    if let LeftForm::Shape(mut f) = app.drawing.in_hand.form.clone() {
        f.combine = model3d::relief::Combine::Subtract;
        f.profile = model3d::relief::Profile::Round;
        f.height = 0.3;
        app.model3d.add_component(&mut app.work, &mut app.layout, f);
    }
    app.drawing.in_hand.form = LeftForm::None;
    app.model3d.add_zero_plane(&mut app.work);
    app.layout.left_tab = app::LeftTab::Modeling;
    app.work.selection.shapes.clear();
    app.layout.view3d = true;
}

pub(super) fn tiled(app: &mut App) {
    both_views(app, app::Tiling::SideBySide);
}

pub(super) fn stacked(app: &mut App) {
    both_views(app, app::Tiling::Stacked);
}

/// The sample project with both views showing at once.
fn both_views(app: &mut App, tiling: app::Tiling) {
    app.load_sample();
    app.work.selection.shapes.clear();
    app.layout.view3d = false;
    app.layout.tiled = Some(tiling);
}

pub(super) fn turnspin(app: &mut App) {
    app.new_file();
    let arc = app
        .work
        .doc
        .add_vector(vec![geom::Path { pts: vec![[2.0, 5.0], [3.0, 6.2], [5.0, 6.4], [7.0, 6.0], [8.0, 5.0]], closed: false }], Prim::Free);
    app.work.selection.shapes = vec![arc];
    app.model3d.model_tools.open_turn_spin(&app.work.doc.job);
    if let Some(form) = app.model3d.model_tools.turn {
        app.model3d.model_tools.turn_spin(&mut app.work, form);
    }
    app.layout.view3d = true;
}

pub(super) fn distortcomp(app: &mut App) {
    app.load_sample();
    app.work.selection.shapes.clear();
    app.work.selection.component = Some(1);
    app.drawing.in_hand.start_xform(&app.work, &mut app.layout, app::Xform::Distort);
    app.work.selection.component = Some(1);
    app.drawing.distort.apply_envelope(
        &mut app.work,
        &mut app.drawing.rules,
        drawing::types::EnvelopeKind::BoundingBox,
        app.drawing.in_hand.form.wants_own_box(),
    );
    if let Some(c) = app.drawing.distort.envelope.as_ref().map(|e| e.corners[2]) {
        app.drawing.distort.move_envelope_corner(&mut app.work, 2, [c[0] + 2.0, c[1] + 1.0]);
    }
    app.layout.view3d = false;
}

pub(super) fn draftmodel(app: &mut App) {
    app.load_sample();
    app.layout.view3d = false;
    app.model3d.open_draft_model(&mut app.work);
}

pub(super) fn slicemodel(app: &mut App) {
    app.load_sample();
    app.layout.view3d = false;
    app.work.doc.job.set_thickness(0.12);
    app.model3d.model_tools.open_slice_model(&mut app.work);
}

pub(super) fn offsetmodel(app: &mut App) {
    app.load_sample();
    app.layout.view3d = false;
    app.model3d.open_offset_model(&mut app.work);
}

pub(super) fn splitcomp(app: &mut App) {
    app.load_sample();
    let line = app.work.doc.add_vector(vec![geom::Path { pts: vec![[5.0, 2.0], [5.0, 9.9]], closed: false }], Prim::Free);
    app.work.selection.shapes = vec![line];
    app.work.selection.component = Some(1);
    modeltools::split_component(&mut app.work);
    app.work.model_dirty = true;
    app.layout.view3d = false;
}

pub(super) fn texturesum(app: &mut App) {
    app.load_sample();
    app.layout.view3d = false;
    app.work.doc.variables = vec![formula::Variable { name: "grain".into(), value: 0.25 }].into();
    app.machining.start_op(&mut app.work, &mut app.drawing.pictures, cam::toolpath::OpKind::Texture);
    let context = app.work.doc.variables.context(&app.work.doc.job);
    if let RightMode::Op { op, .. } = &mut app.machining.right {
        op.formulas.texture_length = "{grain}*2".into();
        let _ = op.formulas.clone().apply(op, &context);
    }
}
