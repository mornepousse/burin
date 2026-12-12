//! The sample drawings and pictures several screens share.

use crate::project::Prim;
use crate::ui::*;
use crate::{cam, geom, model3d};
use cam::toolpath::{blank_op, default_tools, generate, JobSize, OpKind, Side};

/// A square part held by tabs, cut with a 6 mm tool, with one tab in the middle of the job.
pub(in crate::ui) fn tab_demo(app: &mut App, tab_length: f64) {
    app.load_sample();
    app.work.doc = crate::project::Doc::default();
    app.work.doc.set_units(crate::project::Units::Mm);
    let job = &mut app.work.doc.job;
    job.set_width(240.0);
    job.set_height(240.0);
    job.set_thickness(12.0);
    let size = JobSize::new(240.0, 240.0, 12.0);
    let machine = app.work.doc.machine_on_job();
    let mut tool =
        default_tools().into_iter().find(|t| t.metric && t.kind == model3d::relief::ToolKind::EndMill).expect("an end mill in millimetres");
    tool.name = "End Mill (6 mm)".into();
    (tool.dia, tool.pass_depth) = (6.0, 6.0);
    let op_at = |c: [f64; 2]| {
        let mut op = blank_op(
            OpKind::Profile,
            "Part with tabs".into(),
            tool.clone(),
            12.0,
            vec![geom::Path::closed(geom::rect(c, 80.0, 80.0, 0.0))],
        );
        op.side = Side::Outside;
        op.tabs = true;
        op.tab_length = tab_length;
        op.tab_thickness = 3.0;
        op.tab_count = 4;
        op
    };
    // Where the first tab falls, to move the part so it's in the middle.
    let first = generate(&op_at([120.0, 120.0]), machine, &size, None).expect("the demo's toolpath");
    let raised: Vec<[f64; 3]> = first.iter().filter(|m| !m.rapid && (m.p[2] + 9.0).abs() < 1e-9).map(|m| m.p).collect();
    let end = raised.iter().position(|p| (p[0] - raised[0][0]).hypot(p[1] - raised[0][1]) > 30.0).unwrap_or(raised.len());
    let (a, b) = (raised[0], raised[end - 1]);
    let centre = [240.0 - (a[0] + b[0]) / 2.0, 240.0 - (a[1] + b[1]) / 2.0];
    let op = op_at(centre);
    let moves = generate(&op, machine, &size, None).expect("the demo's toolpath");
    let made = app.machining.keep_calculated(&mut app.work, vec![(op, std::sync::Arc::new(moves))], None);
    app.show_worked_out(made);
    app.work.notices.message = None;
    app.layout.view3d = true;
    app.preview(vec![0]);
    app.work.notices.message = None;
    app.model3d.view.finish_preview(&app.work.doc);
    app.work.doc.toolpaths[0].visible = false;
    app.machining.right_open = false;
    app.model3d.view.cam =
        model::view3d::Camera { yaw: 25f32.to_radians(), tilt: 35f32.to_radians(), zoom: 12.0, pan: egui::Vec2::ZERO, flat: false };
}

/// A made-up picture for the photo V-carve scenes and tests: a ball lit from the top left on a
/// ground fading from dark to light.
pub(in crate::ui) fn invented_picture() -> image::GrayImage {
    image::GrayImage::from_fn(240, 180, |x, y| {
        let (u, v) = (x as f64 / 240.0, y as f64 / 180.0);
        let ground = 0.35 + 0.5 * u;
        let (dx, dy) = (u - 0.5, (v - 0.5) * 0.75);
        let r = (dx * dx + dy * dy).sqrt() / 0.3;
        let light = if r < 1.0 {
            let z = (1.0 - r * r).sqrt();
            (0.15 + 0.85 * ((-dx * 0.6 - dy * 0.6) / 0.3 + z * 0.55).max(0.0)).min(1.0)
        } else {
            ground
        };
        image::Luma([(light * 255.0) as u8])
    })
}

/// A circle of radius 1.2 in the job's upper right, selected.
pub(super) fn circle(app: &mut App) {
    let (c, r) = ([4.3034, 5.9983], 1.2);
    let id = app.work.doc.add_vector(vec![geom::Path::closed(geom::circle(c, r))], Prim::Circle { c, r });
    app.work.selection.shapes = vec![id];
}

/// A small made-up picture for checking the trace screen.
pub(super) fn demo_picture() -> crate::project::pictures::Image {
    let (w, h) = (400usize, 300usize);
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let (dx, dy) = (x as f64 - 130.0, y as f64 - 150.0);
            let r = dx.hypot(dy);
            let c: [u8; 3] = if r < 45.0 {
                [235, 180, 40]
            } else if r < 95.0 {
                [30, 30, 40]
            } else if (250..360).contains(&x) && (70..230).contains(&y) {
                [190, 50, 50]
            } else {
                [250, 250, 250]
            };
            rgba.extend_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
    crate::project::pictures::Image { w, h, rgba: std::sync::Arc::new(rgba) }
}

/// A folder of the computer's temporary files for a screen's own files, called `what`: one for each
/// thread, so that two screens shown at once in tests never write over each other, and no more
/// folders than threads however often the tests run.
pub(super) fn sample_folder(what: &str) -> std::path::PathBuf {
    let thread = format!("{:?}", std::thread::current().id()).chars().filter(char::is_ascii_digit).collect::<String>();
    let dir = std::env::temp_dir().join(format!("burin-{what}-{thread}"));
    let _ = std::fs::create_dir_all(&dir);
    dir
}
