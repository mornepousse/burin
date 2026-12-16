//! The screens of job setup: material, zero, faces, no-go areas.

use super::samples;
use crate::project::{Datum, Prim};
use crate::ui::*;
use crate::{cam, geom};
use app::{LeftForm, RightMode};

pub(super) fn origin(app: &mut App) {
    circle_with_centre_origin(app);
}

pub(super) fn origin_set(app: &mut App) {
    circle_with_centre_origin(app);
    app.open_job_setup();
}

/// A selected circle on a job whose origin is its centre.
fn circle_with_centre_origin(app: &mut App) {
    app.new_file();
    app.confirm_job();
    let circle = app.work.doc.add_vector(vec![geom::Path::closed(geom::circle([5.0, 5.0], 2.0))], Prim::Free);
    app.work.selection.shapes = vec![circle];
    app.work.doc.job.datum = Datum::Centre;
}

pub(super) fn millimetres(app: &mut App) {
    app.new_file();
    app.confirm_job();
    let (c, r) = ([300.0, 200.0], 80.0);
    let id = app.work.doc.add_vector(vec![geom::Path::closed(geom::circle(c, r))], Prim::Circle { c, r });
    app.work.selection.shapes = vec![id];
    app.machining.right_open = true;
    app.machining.start_op(&mut app.work, &mut app.drawing.pictures, cam::toolpath::OpKind::Profile);
    app.calculate_op();
    app.work.selection.shapes = vec![id];
    app.machining.start_op(&mut app.work, &mut app.drawing.pictures, cam::toolpath::OpKind::Pocket);
    app.calculate_op();
    app.layout.view3d = false;
    app.drawing.in_hand.start_xform(&app.work, &mut app.layout, app::Xform::Move);
    app.machining.right = RightMode::List;
}

pub(super) fn board(app: &mut App) {
    app.files.metric_by_default = true;
    app.new_file();
    app.work.doc.job.set_thickness(13.0);
    app.work.doc.job.set_spoil_board(3.0);
}

pub(super) fn boardmaterial(app: &mut App) {
    cut_into_spoil_board(app);
    app.machining.right = RightMode::Material(Box::new(app.work.doc.clone()));
}

pub(super) fn boardalert(app: &mut App) {
    cut_into_spoil_board(app);
    app.machining.right = RightMode::List;
    app.machining.recalculate_all(&mut app.work, &mut app.model3d);
}

/// A circle cut deeper than the material and its spoil board together, in millimetres.
fn cut_into_spoil_board(app: &mut App) {
    app.files.metric_by_default = true;
    app.new_file();
    app.confirm_job();
    app.work.doc.job.set_thickness(13.0);
    app.work.doc.job.set_spoil_board(3.0);
    let id = app.work.doc.add_vector(vec![geom::Path::closed(geom::circle([300.0, 200.0], 80.0))], Prim::Free);
    app.work.selection.shapes = vec![id];
    app.machining.right_open = true;
    app.machining.start_op(&mut app.work, &mut app.drawing.pictures, cam::toolpath::OpKind::Profile);
    if let RightMode::Op { op, .. } = &mut app.machining.right {
        op.cut_depth = 16.5;
        op.tool.pass_depth = 100.0;
    }
    app.calculate_op();
    app.layout.view3d = false;
}

pub(super) fn zero(app: &mut App) {
    app.files.metric_by_default = true;
    app.new_file();
    app.confirm_job();
    let id = app.work.doc.add_vector(vec![geom::Path::closed(geom::circle([300.0, 200.0], 80.0))], Prim::Free);
    app.work.selection.shapes = vec![id];
    app.work.doc.job.set_origin([317.0, 228.0]);
    app.drawing.view2d.grid = true;
    app.drawing.in_hand.start_xform(&app.work, &mut app.layout, app::Xform::Move);
}

pub(super) fn material_changed(app: &mut App) {
    app.load_sample();
    app.layout.view3d = false;
    app.machining.right = RightMode::List;
    app.machining.stale.ask = true;
}

pub(super) fn plates(app: &mut App) {
    app.new_file();
    app.work.doc.job.units = crate::project::Units::Mm;
    app.work.doc.job.set_width(400.0);
    app.work.doc.job.set_height(400.0);
    app.work.doc.job.set_thickness(3.0);
    let frame = app.work.doc.add_vector(vec![geom::Path::closed(geom::rect([60.0, 50.0], 114.0, 98.0, 0.0))], crate::project::Prim::Free);
    let prim = crate::project::Prim::Text { at: [20.0, 40.0], height: 20.0, text: "Name".into(), style: Default::default() };
    let text = app.work.doc.add_vector(prim.paths(), prim);
    app.work.selection.shapes = vec![frame, text];
    app.shape_windows.open_plates(&mut app.work);
    if let Some(f) = &mut app.shape_windows.plates {
        f.plates.data = "Name;Room\nAnna;12\nBob;7\n".into();
        f.plates.separator = crate::formula::Separator::Semicolon;
        f.plates.titles = true;
    }
}

pub(super) fn allsides(app: &mut App) {
    circle_cut_from_both_sides(app);
}

pub(super) fn multisided(app: &mut App) {
    circle_cut_from_both_sides(app);
    app.model3d.view.reset_preview();
    app.layout.view3d = true;
    app.model3d.view.cam =
        model::view3d::Camera { yaw: 25f32.to_radians(), tilt: 75f32.to_radians(), zoom: 1.3, pan: egui::Vec2::ZERO, flat: false };
}

/// The same circle from each side, each cut a little past half way: it comes out whole.
fn circle_cut_from_both_sides(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    app.work.doc.job.two_sided = true;
    app.machining.right_open = true;
    for (face, y) in [(0u8, 6.0), (1u8, 4.0)] {
        app.work.doc.active_face = face;
        let c = app.work.doc.add_vector(vec![geom::Path::closed(geom::circle([4.5, y], 2.0))], Prim::Free);
        app.work.selection.shapes = vec![c];
        app.machining.start_op(&mut app.work, &mut app.drawing.pictures, cam::toolpath::OpKind::Profile);
        if let RightMode::Op { op, .. } = &mut app.machining.right {
            op.cut_depth = app.work.doc.job.thickness() * 0.55;
        }
        app.calculate_op();
    }
    app.work.doc.active_face = 0;
    app.work.selection.shapes.clear();
    app.machining.right = RightMode::Preview;
    app.preview_all_sides();
    app.work.notices.message = None;
    app.model3d.view.finish_preview(&app.work.doc);
    app.model3d.view.cam =
        model::view3d::Camera { yaw: 25f32.to_radians(), tilt: 40f32.to_radians(), zoom: 1.3, pan: egui::Vec2::ZERO, flat: false };
}

pub(super) fn bottomside(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    samples::circle(app);
    app.work.doc.job.two_sided = true;
    app.work.doc.active_face = 1;
    app.work.doc.add_vector(vec![geom::Path::closed(vec![[5.5, 2.0], [8.5, 2.0], [8.5, 4.5], [5.5, 4.5]])], Prim::Free);
    app.work.selection.shapes.clear();
}

/// Two clamps on the sample, drawn in red, with their window open.
pub(super) fn nogo(app: &mut App) {
    app.load_sample();
    app.layout.view3d = false;
    let (w, h) = (app.work.doc.job.width(), app.work.doc.job.height());
    app.work.doc.no_go = vec![
        geom::Path::closed(geom::rect([w * 0.5, -h * 0.04], w * 0.12, h * 0.1, 0.0)),
        geom::Path::closed(geom::rect([w * 1.04, h * 0.5], w * 0.1, h * 0.12, 0.0)),
    ];
    app.machining.no_go_open = true;
}

pub(super) fn boxmaker(app: &mut App) {
    app.new_file();
    app.work.doc.job.units = crate::project::Units::Mm;
    app.work.doc.job.set_width(600.0);
    app.work.doc.job.set_height(400.0);
    app.work.doc.job.set_thickness(6.0);
    app.shape_windows.open_box_maker(&app.work.doc);
    if let Some(f) = &mut app.shape_windows.box_maker {
        f.spec.lid = crate::boxes::Lid::SlipOn;
        f.spec.dividers = [2, 1];
    }
}

/// The Make tab open on the hole pattern, in a job of millimetres.
pub(super) fn makers(app: &mut App) {
    app.new_file();
    app.work.doc.job.units = crate::project::Units::Mm;
    app.work.doc.job.set_width(600.0);
    app.work.doc.job.set_height(400.0);
    app.work.doc.job.set_thickness(18.0);
    app.drawing.in_hand.form = LeftForm::None;
    app.layout.left_tab = crate::ui::app::LeftTab::Make;
    app.layout.left_open = true;
    app.shape_windows.makers.open_family(crate::makers::Family::Mechanical);
    app.shape_windows.makers.choose(crate::makers::find("hole_pattern").unwrap());
}

/// The Butterfly Keys window, over a line where two boards meet.
pub(super) fn butterflykeys(app: &mut App) {
    app.new_file();
    app.work.doc.job.units = crate::project::Units::Mm;
    app.work.doc.job.set_width(600.0);
    app.work.doc.job.set_height(400.0);
    app.work.doc.job.set_thickness(20.0);
    let line = vec![crate::geom::Path::open(vec![[100.0, 200.0], [500.0, 200.0]])];
    let id = app.work.doc.add_vector(line, crate::project::Prim::Free);
    app.work.selection.shapes = vec![id];
    app.shape_windows.open_keys(&mut app.work);
}
