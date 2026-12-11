//! The screens of cuts carved in the 3D preview: three cuts seen close and far, tabs, the sample
//! project, and a job opened from its file.

use crate::project::Prim;
use crate::ui::states::samples::tab_demo;
use crate::ui::*;
use crate::{cam, geom};
use app::RightMode;

pub(in crate::ui::states) fn sharp3d(app: &mut App) {
    three_cuts_carved(app);
    app.model3d.view.cam.zoom = 3.0;
}

pub(in crate::ui::states) fn sharp3dfar(app: &mut App) {
    three_cuts_carved(app);
}

pub(in crate::ui::states) fn toodeep(app: &mut App) {
    three_cuts(app);
    app.layout.view3d = false;
    app.machining.right = RightMode::List;
    app.machining.recalculate_all(&mut app.work, &mut app.model3d);
}

/// The three cuts carved in the preview, the toolpaths hidden.
fn three_cuts_carved(app: &mut App) {
    three_cuts(app);
    app.machining.right = RightMode::Preview;
    app.layout.view3d = true;
    app.preview(vec![0, 1, 2]);
    app.work.notices.message = None;
    app.model3d.view.finish_preview(&app.work.doc);
    for t in &mut app.work.doc.toolpaths {
        t.visible = false;
    }
}

/// A pocket in a square, a circle cut deeper than the board, and a shallow pocket in a star, in millimetres.
fn three_cuts(app: &mut App) {
    app.files.metric_by_default = true;
    app.new_file();
    app.confirm_job();
    let square = app.work.doc.add_vector(vec![geom::Path::closed(geom::rect([180.0, 210.0], 240.0, 180.0, 0.0))], Prim::Free);
    let round = app.work.doc.add_vector(vec![geom::Path::closed(geom::circle([440.0, 240.0], 90.0))], Prim::Free);
    let star = app
        .work
        .doc
        .add_vector(vec![geom::Path::closed(vec![[100.0, 40.0], [330.0, 60.0], [400.0, 30.0], [520.0, 110.0], [250.0, 95.0]])], Prim::Free);
    app.machining.right_open = true;
    let pass = |app: &mut App, ids: Vec<u64>, kind, depth: f64, setup: &dyn Fn(&mut cam::toolpath::Op)| {
        app.work.selection.shapes = ids;
        app.machining.start_op(&mut app.work, &mut app.drawing.pictures, kind);
        if let RightMode::Op { op, .. } = &mut app.machining.right {
            op.cut_depth = depth;
            op.tool.pass_depth = 100.0;
            setup(op);
        }
        app.calculate_op();
    };
    pass(app, vec![square], cam::toolpath::OpKind::Pocket, 6.0, &|_| {});
    pass(app, vec![round], cam::toolpath::OpKind::Profile, 18.8, &|op| op.side = cam::toolpath::Side::Inside);
    pass(app, vec![star], cam::toolpath::OpKind::Pocket, 2.0, &|_| {});
    app.work.selection.shapes.clear();
}

pub(in crate::ui::states) fn drawmoves(app: &mut App) {
    app.load_sample();
    app.layout.view3d = true;
    app.machining.right = RightMode::Preview;
    app.layout.shown.block = true;
    app.layout.shown.origin = true;
    app.layout.shown.solid_previews = true;
}

pub(in crate::ui::states) fn shadows(app: &mut App) {
    app.load_sample();
    app.machining.right_open = true;
    app.machining.right = RightMode::Preview;
    app.layout.view3d = true;
    app.preview(vec![0, 1, 2]);
    app.model3d.view.finish_preview(&app.work.doc);
    for t in &mut app.work.doc.toolpaths {
        t.visible = false;
    }
    app.layout.shown.shadows = true;
}

/// A 6 mm tab with a 6 mm tool, and the same tool stopping only 6 mm apart as it used to.
pub(in crate::ui::states) fn tabs(app: &mut App) {
    tab_demo(app, 6.0);
}

pub(in crate::ui::states) fn tabs_before(app: &mut App) {
    tab_demo(app, 0.001);
}

pub(in crate::ui::states) fn carved(app: &mut App) {
    app.load_sample();
    app.machining.right_open = true;
    app.machining.right = RightMode::Preview;
    app.layout.view3d = true;
    app.preview(vec![0, 1, 2]);
    app.model3d.view.finish_preview(&app.work.doc);
    for t in &mut app.work.doc.toolpaths {
        t.visible = false;
    }
}

/// The sample project carved in the preview, for the website's picture of the 3D preview.
pub(in crate::ui::states) fn sample3d(app: &mut App) {
    open_carved_job(app, "sample3d");
}

/// A real job carved in the preview, for looking at it closely (`file:<path>`), or the sample project for the website's picture of the
/// 3D preview (`sample3d`).
pub(in crate::ui::states) fn open_carved_job(app: &mut App, state: &str) {
    // BURIN_CAM is zoom,yaw,tilt,pan x,pan y.
    if let Some(path) = state.strip_prefix("file:") {
        if let Err(why) = app.open_path(path.into()) {
            eprintln!("{why}");
        }
    } else {
        app.load_sample();
        app.layout.set_persona(&mut app.drawing, &mut app.machining, app::Persona::Machining);
    }
    app.machining.right_open = true;
    app.machining.right = RightMode::Preview;
    app.layout.view3d = true;
    let all: Vec<usize> = (0..app.work.doc.toolpaths.len()).collect();
    let started = crate::platform::Instant::now();
    app.preview(all);
    app.work.notices.message = None;
    // BURIN_CARVE_SHARE stops the carving part way, the tool where it got to.
    // BURIN_CARVE_FRAMES leaves it uncarved: the pictures carve it a step at a time.
    match std::env::var("BURIN_CARVE_SHARE").ok().and_then(|v| v.parse::<f64>().ok()) {
        Some(share) => app.model3d.view.carve_share(&app.work.doc, share),
        None if std::env::var("BURIN_CARVE_FRAMES").is_ok() => app.model3d.view.carve_share(&app.work.doc, 0.0),
        None => app.model3d.view.finish_preview(&app.work.doc),
    }
    eprintln!("carved in {:?}, {} cells", started.elapsed(), app.model3d.view.carve.sim.as_ref().map_or(0, |s| s.grid.data.len()));
    for t in &mut app.work.doc.toolpaths {
        t.visible = false;
    }
    let cam: Vec<f32> = std::env::var("BURIN_CAM").unwrap_or_default().split(',').filter_map(|v| v.trim().parse().ok()).collect();
    if let [zoom, yaw, tilt, x, y] = cam[..] {
        app.model3d.view.cam =
            model::view3d::Camera { yaw: yaw.to_radians(), tilt: tilt.to_radians(), zoom, pan: egui::vec2(x, y), flat: false };
    }
}
