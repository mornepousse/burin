//! The screens of the 3D model: its components, textures and the carved preview.

use super::samples::{self, demo_picture, invented_picture, tab_demo};
use crate::ui::*;
use crate::{cam, export, formula, geom, model3d};
use app::{LeftForm, Prim, RightMode};

/// The board a photo V-carve screen shows its carving on.
#[derive(PartialEq)]
enum PhotoBoard {
    Plain,
    Painted,
    Plies,
    Backlit,
}

/// How one photo V-carve screen differs from the others.
struct PhotoScreen {
    /// Engraved as a sketch, shallow and at 45 degrees.
    sketch: bool,
    board: PhotoBoard,
    /// Carved in the 3D preview, rather than its form open.
    carved: bool,
}

pub(super) fn smooth(app: &mut App) {
    app.load_sample();
    app.selected_comp = Some(0);
    app.model_tools.smooth = Some(model::modeltools::SmoothForm::default());
    app.view3d = false;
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
    if let Err(why) = app.open_model_bytes("escalier.stl".into(), &export::stl_bytes(&grid, 20_000)) {
        app.message = Some(why);
    }
}

pub(super) fn boardpicture(app: &mut App) {
    app.load_sample();
    let file = std::env::temp_dir().join("burin-photo-sample.png");
    let _ = invented_picture().save(&file);
    let _ = app.look_like_picture(&file, true);
    if let Some(p) = &mut app.doc.job.picture {
        p.wide = 3.0;
    }
    for t in &mut app.doc.toolpaths {
        t.visible = false;
    }
}

pub(super) fn replacebelow(app: &mut App) {
    app.load_sample();
    app.selected_comp = Some(0);
    app.refresh_model();
    app.left_tab = crate::ui::app::LeftTab::Modeling;
    app.open_replace_below();
}

pub(super) fn modeltrim(app: &mut App) {
    app.load_sample();
    let cut = app.doc.add_vector(vec![geom::Path::closed(geom::rect([6.2, 6.0], 2.4, 5.0, 0.0))], Prim::Free);
    app.selected = vec![cut];
    app.selected_comp = Some(1);
    app.reset_component(true);
    app.selected_comp = Some(1);
    app.boundary_around_component();
    app.view3d = false;
}

pub(super) fn extrude(app: &mut App) {
    app.new_file();
    app.left = LeftForm::None;
    // Two loops crossing each other, woven, with a rounded cross section.
    let a = app.doc.add_vector(vec![geom::Path::closed(geom::circle([4.0, 5.0], 2.5))], Prim::Free);
    let b = app.doc.add_vector(vec![geom::Path::closed(geom::circle([6.0, 5.0], 2.5))], Prim::Free);
    let section = app.doc.add_vector(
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
    app.selected = vec![a, b, section];
    app.open_extrude();
    if let Some(mut f) = app.model_tools.extrude.clone() {
        f.weave = true;
        app.extrude(&f);
        app.model_tools.extrude = Some(f);
    }
    app.selected.clear();
    app.left_tab = app::LeftTab::Modeling;
    app.view3d = true;
    app.cam = model::view3d::Camera { yaw: 25f32.to_radians(), tilt: 45f32.to_radians(), zoom: 1.4, pan: egui::Vec2::ZERO, flat: false };
}

/// Drawing in the 3D view, seen without perspective.
pub(super) fn draw_in_3d(app: &mut App) {
    app.load_sample();
    app.view3d = true;
    app.shown.drawing3d = true;
    app.shown.flat = true;
    app.right = RightMode::List;
    app.doc.guides.push(drawing::types::Guide::straight(true, 2.0));
    app.selected = app.doc.vectors.first().map(|v| v.id).into_iter().collect();
    app.handles_on = Some(app.selected.clone());
    app.doc.toolpaths.clear();
}

/// The 3D model on two levels, the second clipped to a ring.
pub(super) fn model_levels(app: &mut App) {
    app.new_file();
    app.left = LeftForm::None;
    app.screen = app::Screen::Work;
    app.left_tab = app::LeftTab::Modeling;
    app.view3d = true;
    let block = |name: &str, x: f64, w: f64, profile| model3d::relief::Component {
        name: name.into(),
        paths: vec![geom::Path::closed(geom::rect([x, 5.0], w, 6.0, 0.0))],
        profile,
        height: 0.2,
        ..Default::default()
    };
    app.doc.components = vec![block("Plaque", 5.0, 8.0, model3d::relief::Profile::Flat)];
    app.add_level();
    app.doc.components.push(block("Tuile", 3.0, 3.0, model3d::relief::Profile::Round));
    app.doc.components.push(block("Tuile 2", 7.0, 3.0, model3d::relief::Profile::Round));
    app.doc.put_on_levels();
    let ring = vec![geom::Path::closed(geom::circle([5.0, 5.0], 2.8)), geom::Path::closed(geom::circle([5.0, 5.0], 1.0))];
    app.doc.levels[1].clip = Some(model3d::levels::Clip { shapes: vec![], paths: ring });
    app.selected_comp = Some(1);
    app.model_dirty = true;
}

pub(super) fn extrudecomp(app: &mut App) {
    app.new_file();
    app.left = LeftForm::None;
    // A rounded bead, used as the cross section and repeated along a wave.
    app.doc.components.push(model3d::relief::Component {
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
    let wave = app.doc.add_vector(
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
    app.selected = vec![wave];
    app.open_extrude();
    app.selected_comp = Some(0);
    if let Some(f) = app.model_tools.extrude.clone() {
        app.extrude(&f);
        app.model_tools.extrude = Some(f);
    }
    app.selected.clear();
    app.left_tab = app::LeftTab::Modeling;
    app.view3d = true;
    app.cam = model::view3d::Camera { yaw: 25f32.to_radians(), tilt: 45f32.to_radians(), zoom: 1.4, pan: egui::Vec2::ZERO, flat: false };
}

pub(super) fn emboss(app: &mut App) {
    app.load_sample();
    app.left = LeftForm::None;
    app.selected.clear();
    let n = app.doc.components.len();
    for i in 0..n {
        app.selected_comp = Some(i);
        app.emboss_component(model::modeltools::EmbossForm { scale: 0.3, smoothness: 0.2 });
    }
    app.left_tab = app::LeftTab::Modeling;
    app.reset_preview();
    app.shown.toolpaths = false;
    app.view3d = true;
    app.right_open = false;
    app.cam = model::view3d::Camera { yaw: 25f32.to_radians(), tilt: 50f32.to_radians(), zoom: 1.3, pan: egui::Vec2::ZERO, flat: false };
}

pub(super) fn sculpt(app: &mut App) {
    app.new_file();
    app.left = LeftForm::None;
    let disc = app.doc.add_vector(vec![geom::Path::closed(geom::circle([5.0, 5.0], 3.5))], Prim::Free);
    app.selected = vec![disc];
    app.open_shape_form(None);
    if let LeftForm::Shape(mut f) = app.left.clone() {
        f.profile = model3d::relief::Profile::Round;
        f.height = 0.3;
        app.add_component(f);
    }
    app.left = LeftForm::None;
    app.selected.clear();
    app.selected_comp = Some(0);
    app.open_sculpt();
    // A ridge deposited across, and a dent removed beside it.
    if let Some(s) = app.sculpt.as_mut() {
        s.tool = model::sculpt::SculptTool::Deposit;
        s.strength = 1.0;
        s.diameter = 1.0;
    }
    for k in 0..30 {
        app.sculpt_at([3.0 + k as f64 * 0.13, 5.6], k == 0, false);
    }
    if let Some(s) = app.sculpt.as_mut() {
        s.tool = model::sculpt::SculptTool::Remove;
    }
    for _ in 0..8 {
        app.sculpt_at([5.5, 3.8], true, false);
    }
    if let Some(s) = app.sculpt.as_mut() {
        s.tool = model::sculpt::SculptTool::Smooth;
    }
    app.cam = model::view3d::Camera { yaw: 25f32.to_radians(), tilt: 45f32.to_radians(), zoom: 1.4, pan: egui::Vec2::ZERO, flat: false };
}

pub(super) fn relief(app: &mut App) {
    relief_form(app);
}

pub(super) fn relief3d(app: &mut App) {
    relief_form(app);
    if let LeftForm::Relief(f) = app.left.clone() {
        app.apply_relief(&f);
    }
}

/// The form that makes a relief of the sample picture.
fn relief_form(app: &mut App) {
    app.new_file();
    app.confirm_job();
    app.open_relief_picture("sample.png".into(), &demo_picture());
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
    let shape = app.doc.add_vector(vec![line], Prim::Free);
    app.selected = vec![shape];
    app.start_op(kind);
}

/// Thread milling round a half inch hole.
pub(super) fn thread(app: &mut App) {
    app.new_file();
    app.confirm_job();
    let hole = app.doc.add_vector(vec![geom::Path::closed(geom::circle([5.0, 5.0], 0.25))], Prim::Circle { c: [5.0, 5.0], r: 0.25 });
    app.selected = vec![hole];
    app.start_op(cam::toolpath::OpKind::Thread);
}

pub(super) fn photo(app: &mut App) {
    photo_carving(app, PhotoScreen { sketch: false, board: PhotoBoard::Plain, carved: false });
}

pub(super) fn photo3d(app: &mut App) {
    photo_carving(app, PhotoScreen { sketch: false, board: PhotoBoard::Plain, carved: true });
}

pub(super) fn painted3d(app: &mut App) {
    photo_carving(app, PhotoScreen { sketch: false, board: PhotoBoard::Painted, carved: true });
}

pub(super) fn plies3d(app: &mut App) {
    photo_carving(app, PhotoScreen { sketch: false, board: PhotoBoard::Plies, carved: true });
}

pub(super) fn lithophane3d(app: &mut App) {
    photo_carving(app, PhotoScreen { sketch: false, board: PhotoBoard::Backlit, carved: true });
}

pub(super) fn engraving(app: &mut App) {
    photo_carving(app, PhotoScreen { sketch: true, board: PhotoBoard::Plain, carved: false });
}

pub(super) fn engraving3d(app: &mut App) {
    photo_carving(app, PhotoScreen { sketch: true, board: PhotoBoard::Plain, carved: true });
}

/// A photo V-carve of an invented picture (a shaded ball on a fading ground), calculated,
/// with its form open or carved in the preview.
fn photo_carving(app: &mut App, screen: PhotoScreen) {
    app.new_file();
    app.confirm_job();
    if screen.board == PhotoBoard::Backlit {
        // A lithophane's thin board: the carving goes most of the way through.
        app.doc.job.thickness = if app.doc.job.unit() == "mm" { 3.0 } else { 0.12 };
    }
    let file = std::env::temp_dir().join("burin-photo-sample.png");
    let _ = invented_picture().save(&file);
    if app.import_bitmap(&file).is_ok() {
        // A third of the job's width, in its middle.
        let (w, h) = (app.doc.job.width / 3.0, app.doc.job.width / 3.0 * 0.75);
        app.doc.bitmaps[0].width = w;
        app.doc.bitmaps[0].at = [(app.doc.job.width - w) / 2.0, (app.doc.job.height - h) / 2.0];
        app.start_op(cam::toolpath::OpKind::Photo);
        photo_settings(app, &screen);
        app.calculate_op();
        photo_board(app, &screen);
        if screen.carved {
            app.right_open = true;
            app.right = RightMode::Preview;
            app.view3d = true;
            app.preview(vec![0]);
            app.finish_preview();
            app.doc.toolpaths[0].visible = false;
            app.doc.bitmaps[0].visible = false;
        } else {
            app.selected_tp = Some(0);
            app.edit_toolpath();
        }
    }
}

/// What the open photo form is set to for this screen, before it is calculated.
fn photo_settings(app: &mut App, screen: &PhotoScreen) {
    if screen.sketch {
        if let RightMode::Op { op, .. } = &mut app.right {
            if let Some(photo) = op.photo.as_mut() {
                photo.sketch = true;
            }
            op.cut_depth = 0.03;
            op.raster_angle = 45.0;
        }
    }
    if screen.board == PhotoBoard::Backlit {
        // Light parts thin, so they glow.
        if let RightMode::Op { op, .. } = &mut app.right {
            if let Some(photo) = op.photo.as_mut() {
                photo.light_deep = true;
            }
        }
    }
}

/// The same carving on a painted board, or on plies.
fn photo_board(app: &mut App, screen: &PhotoScreen) {
    match screen.board {
        PhotoBoard::Plain => {}
        PhotoBoard::Painted => app.doc.job.layers = model3d::layers::BoardLayers::painted(app.doc.job.thickness),
        PhotoBoard::Plies => app.doc.job.layers = model3d::layers::BoardLayers::laminated(app.doc.job.thickness / 2.0),
        PhotoBoard::Backlit => app.doc.job.layers = model3d::layers::BoardLayers::backlit(app.doc.job.thickness),
    }
}

/// A moulding with its profile picked first and its rail last: the profile is found anyway,
/// and the strip the rail carves shows on the drawing.
pub(super) fn moulding(app: &mut App) {
    app.new_file();
    app.confirm_job();
    let (w, h) = (app.doc.job.width, app.doc.job.height);
    let profile = geom::Path::open(vec![[w * 0.08, h * 0.12], [w * 0.1, h * 0.17], [w * 0.13, h * 0.19], [w * 0.16, h * 0.2]]);
    let rail = geom::Path::closed(geom::rect([w * 0.55, h * 0.55], w * 0.55, h * 0.5, 0.0));
    let a = app.doc.add_vector(vec![profile], Prim::Free);
    let b = app.doc.add_vector(vec![rail], Prim::Free);
    app.selected = vec![a, b];
    app.start_op(cam::toolpath::OpKind::Moulding);
}

pub(super) fn sharp3d(app: &mut App) {
    three_cuts_carved(app);
    app.cam.zoom = 3.0;
}

pub(super) fn sharp3dfar(app: &mut App) {
    three_cuts_carved(app);
}

pub(super) fn toodeep(app: &mut App) {
    three_cuts(app);
    app.view3d = false;
    app.right = RightMode::List;
    app.recalculate_all();
}

/// The three cuts carved in the preview, the toolpaths hidden.
fn three_cuts_carved(app: &mut App) {
    three_cuts(app);
    app.right = RightMode::Preview;
    app.view3d = true;
    app.preview(vec![0, 1, 2]);
    app.message = None;
    app.finish_preview();
    for t in &mut app.doc.toolpaths {
        t.visible = false;
    }
}

/// A pocket in a square, a circle cut deeper than the board, and a shallow pocket in a star, in millimetres.
fn three_cuts(app: &mut App) {
    app.metric_by_default = true;
    app.new_file();
    app.confirm_job();
    let square = app.doc.add_vector(vec![geom::Path::closed(geom::rect([180.0, 210.0], 240.0, 180.0, 0.0))], Prim::Free);
    let round = app.doc.add_vector(vec![geom::Path::closed(geom::circle([440.0, 240.0], 90.0))], Prim::Free);
    let star = app
        .doc
        .add_vector(vec![geom::Path::closed(vec![[100.0, 40.0], [330.0, 60.0], [400.0, 30.0], [520.0, 110.0], [250.0, 95.0]])], Prim::Free);
    app.right_open = true;
    let pass = |app: &mut App, ids: Vec<u64>, kind, depth: f64, setup: &dyn Fn(&mut cam::toolpath::Op)| {
        app.selected = ids;
        app.start_op(kind);
        if let RightMode::Op { op, .. } = &mut app.right {
            op.cut_depth = depth;
            op.tool.pass_depth = 100.0;
            setup(op);
        }
        app.calculate_op();
    };
    pass(app, vec![square], cam::toolpath::OpKind::Pocket, 6.0, &|_| {});
    pass(app, vec![round], cam::toolpath::OpKind::Profile, 18.8, &|op| op.side = cam::toolpath::Side::Inside);
    pass(app, vec![star], cam::toolpath::OpKind::Pocket, 2.0, &|_| {});
    app.selected.clear();
}

pub(super) fn model(app: &mut App) {
    app.load_sample();
    app.right_open = true;
    app.right = RightMode::List;
    app.view3d = true;
}

pub(super) fn drawmoves(app: &mut App) {
    app.load_sample();
    app.view3d = true;
    app.right = RightMode::Preview;
    app.shown.block = true;
    app.shown.origin = true;
    app.shown.solid_previews = true;
}

pub(super) fn wavetexture(app: &mut App) {
    app.new_file();
    app.doc.job.units = app::Units::Mm;
    (app.doc.job.width, app.doc.job.height, app.doc.job.thickness) = (400.0, 300.0, 18.0);
    app.doc.add_vector(vec![geom::Path::closed(geom::rect([160.0, 160.0], 110.0, 90.0, 0.0))], app::Prim::Free);
    app.start_xform(app::Xform::WaveTexture);
    app.selected.clear();
}

pub(super) fn texture(app: &mut App) {
    app.new_file();
    app.left = LeftForm::None;
    let star = app.doc.add_vector(vec![geom::Path::closed(geom::circle([1.0, 1.0], 0.8))], Prim::Free);
    app.selected = vec![star];
    app.open_shape_form(None);
    if let LeftForm::Shape(mut f) = app.left.clone() {
        f.profile = model3d::relief::Profile::Round;
        f.height = 0.2;
        app.add_component(f);
    }
    app.left = LeftForm::None;
    let bound = app.doc.add_vector(vec![geom::Path::closed(geom::circle([5.0, 5.0], 4.5))], Prim::Free);
    app.selected = vec![bound];
    app.selected_comp = Some(0);
    app.texture_area(model::modeltools::TextureForm { spacing: [10.0, 10.0], shift: [50.0, 0.0], mirror: [0; 4] });
    app.selected.clear();
    app.left_tab = app::LeftTab::Modeling;
    app.view3d = true;
}

pub(super) fn zeroplane(app: &mut App) {
    app.new_file();
    app.left = LeftForm::None;
    samples::circle(app);
    app.open_shape_form(None);
    if let LeftForm::Shape(mut f) = app.left.clone() {
        f.combine = model3d::relief::Combine::Subtract;
        f.profile = model3d::relief::Profile::Round;
        f.height = 0.3;
        app.add_component(f);
    }
    app.left = LeftForm::None;
    app.add_zero_plane();
    app.left_tab = app::LeftTab::Modeling;
    app.selected.clear();
    app.view3d = true;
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
    app.selected.clear();
    app.view3d = false;
    app.tiled = Some(tiling);
}

pub(super) fn turnspin(app: &mut App) {
    app.new_file();
    let arc = app
        .doc
        .add_vector(vec![geom::Path { pts: vec![[2.0, 5.0], [3.0, 6.2], [5.0, 6.4], [7.0, 6.0], [8.0, 5.0]], closed: false }], Prim::Free);
    app.selected = vec![arc];
    app.open_turn_spin();
    if let Some(form) = app.model_tools.turn {
        app.turn_spin(form);
    }
    app.view3d = true;
}

pub(super) fn distortcomp(app: &mut App) {
    app.load_sample();
    app.selected.clear();
    app.selected_comp = Some(1);
    app.start_xform(app::Xform::Distort);
    app.selected_comp = Some(1);
    app.apply_envelope(drawing::types::EnvelopeKind::BoundingBox);
    if let Some(c) = app.envelope.as_ref().map(|e| e.corners[2]) {
        app.move_envelope_corner(2, [c[0] + 2.0, c[1] + 1.0]);
    }
    app.view3d = false;
}

pub(super) fn draftmodel(app: &mut App) {
    app.load_sample();
    app.view3d = false;
    app.open_draft_model();
}

pub(super) fn slicemodel(app: &mut App) {
    app.load_sample();
    app.view3d = false;
    app.doc.job.thickness = 0.12;
    app.open_slice_model();
}

pub(super) fn offsetmodel(app: &mut App) {
    app.load_sample();
    app.view3d = false;
    app.open_offset_model();
}

pub(super) fn splitcomp(app: &mut App) {
    app.load_sample();
    let line = app.doc.add_vector(vec![geom::Path { pts: vec![[5.0, 2.0], [5.0, 9.9]], closed: false }], Prim::Free);
    app.selected = vec![line];
    app.selected_comp = Some(1);
    app.split_component();
    app.model_dirty = true;
    app.view3d = false;
}

pub(super) fn texturesum(app: &mut App) {
    app.load_sample();
    app.view3d = false;
    app.doc.variables = vec![formula::Variable { name: "grain".into(), value: 0.25 }];
    app.start_op(cam::toolpath::OpKind::Texture);
    let context = app.formula_context();
    if let RightMode::Op { op, .. } = &mut app.right {
        op.formulas.texture_length = "{grain}*2".into();
        let _ = op.formulas.clone().apply(op, &context);
    }
}

pub(super) fn shadows(app: &mut App) {
    app.load_sample();
    app.right_open = true;
    app.right = RightMode::Preview;
    app.view3d = true;
    app.preview(vec![0, 1, 2]);
    app.finish_preview();
    for t in &mut app.doc.toolpaths {
        t.visible = false;
    }
    app.shown.shadows = true;
}

/// A 6 mm tab with a 6 mm tool, and the same tool stopping only 6 mm apart as it used to.
pub(super) fn tabs(app: &mut App) {
    tab_demo(app, 6.0);
}

pub(super) fn tabs_before(app: &mut App) {
    tab_demo(app, 0.001);
}

pub(super) fn carved(app: &mut App) {
    app.load_sample();
    app.right_open = true;
    app.right = RightMode::Preview;
    app.view3d = true;
    app.preview(vec![0, 1, 2]);
    app.finish_preview();
    for t in &mut app.doc.toolpaths {
        t.visible = false;
    }
}

/// The sample project carved in the preview, for the website's picture of the 3D preview.
pub(super) fn sample3d(app: &mut App) {
    open_carved_job(app, "sample3d");
}

/// A real job carved in the preview, for looking at it closely (`file:<path>`), or the sample project for the website's picture of the
/// 3D preview (`sample3d`).
pub(super) fn open_carved_job(app: &mut App, state: &str) {
    // BURIN_CAM is zoom,yaw,tilt,pan x,pan y.
    if let Some(path) = state.strip_prefix("file:") {
        if let Err(why) = app.open_path(path.into()) {
            eprintln!("{why}");
        }
    } else {
        app.load_sample();
        app.set_persona(app::Persona::Machining);
    }
    app.right_open = true;
    app.right = RightMode::Preview;
    app.view3d = true;
    let all: Vec<usize> = (0..app.doc.toolpaths.len()).collect();
    let started = crate::platform::Instant::now();
    app.preview(all);
    app.message = None;
    // BURIN_CARVE_SHARE stops the carving part way, the tool where it got to.
    // BURIN_CARVE_FRAMES leaves it uncarved: the pictures carve it a step at a time.
    match std::env::var("BURIN_CARVE_SHARE").ok().and_then(|v| v.parse::<f64>().ok()) {
        Some(share) => app.carve_share(share),
        None if std::env::var("BURIN_CARVE_FRAMES").is_ok() => app.carve_share(0.0),
        None => app.finish_preview(),
    }
    eprintln!("carved in {:?}, {} cells", started.elapsed(), app.carve.sim.as_ref().map_or(0, |s| s.grid.data.len()));
    for t in &mut app.doc.toolpaths {
        t.visible = false;
    }
    let cam: Vec<f32> = std::env::var("BURIN_CAM").unwrap_or_default().split(',').filter_map(|v| v.trim().parse().ok()).collect();
    if let [zoom, yaw, tilt, x, y] = cam[..] {
        app.cam = model::view3d::Camera { yaw: yaw.to_radians(), tilt: tilt.to_radians(), zoom, pan: egui::vec2(x, y), flat: false };
    }
}
