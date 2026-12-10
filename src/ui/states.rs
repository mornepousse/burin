//! The screens the program can open on with `--open <name>`, for pictures of it (the
//! `--screenshot` checks, the documentation) and for tests: each sets up a job and the panels
//! as that screen shows them.
//!
//! Nobody reaches these from the program itself, so the `unwrap`s here are fine: a screen that
//! can't be set up should stop there and say so, rather than give a picture of something else.

use super::*;
use crate::{cam, export, fonts, formula, geom, model3d};
use app::{Datum, DrawForm, DrawKind, LeftForm, Prim, RightMode};

/// A square part held by tabs, cut with a 6 mm tool, with one tab in the middle of the job.
pub(crate) fn tab_demo(app: &mut App, tab_length: f64) {
    use cam::toolpath::{blank_op, default_tools, generate, JobSize, OpKind, Side};
    app.load_sample();
    app.doc = app::Doc::default();
    app.doc.set_units(app::Units::Mm);
    let job = &mut app.doc.job;
    (job.width, job.height, job.thickness) = (240.0, 240.0, 12.0);
    let size = JobSize { width: 240.0, height: 240.0, thickness: 12.0 };
    let machine = app.doc.machine_on_job();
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
    app.keep_calculated(vec![(op, std::sync::Arc::new(moves))], None);
    app.message = None;
    app.view3d = true;
    app.preview(vec![0]);
    app.message = None;
    app.finish_preview();
    app.doc.toolpaths[0].visible = false;
    app.right_open = false;
    app.cam = model::view3d::Camera { yaw: 25f32.to_radians(), tilt: 35f32.to_radians(), zoom: 12.0, pan: egui::Vec2::ZERO, flat: false };
}

/// A made-up picture for the photo V-carve scenes and tests: a ball lit from the top left on a
/// ground fading from dark to light.
pub(crate) fn invented_picture() -> image::GrayImage {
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

/// A real job carved in the preview, for looking at it closely (`file:<path>`), or the sample project for the website's picture of the
/// 3D preview (`sample3d`).
fn open_carved_job(app: &mut App, state: &str) {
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

/// A circle of radius 1.2 in the job's upper right, selected.
fn circle(app: &mut App) {
    let (c, r) = ([4.3034, 5.9983], 1.2);
    let id = app.doc.add_vector(vec![geom::Path::closed(geom::circle(c, r))], Prim::Circle { c, r });
    app.selected = vec![id];
}

/// Opens one of the known screens, for checking the look against the pictures.
pub(crate) fn open_state(app: &mut App, state: &str) {
    // The numbers below are in inches; only this one shows a new job as it really starts.
    app.metric_by_default = state == "millimetres";
    app.background_recalc = false;
    app.surface.in_background = false;
    if state == "sample3d" || state.starts_with("file:") {
        open_carved_job(app, state);
        return;
    }
    let _handled = drawing_scenes(app, state)
        || model_scenes(app, state)
        || toolpath_scenes(app, state)
        || job_scenes(app, state)
        || sheet_scenes(app, state)
        || machine_scenes(app, state)
        || dialog_scenes(app, state);
}

/// Shapes drawn, edited, moved and measured on the 2D drawing. Returns whether `state` is one of them.
fn drawing_scenes(app: &mut App, state: &str) -> bool {
    match state {
        "job" => app.new_file(),
        "drawing" => {
            app.new_file();
            app.left = LeftForm::None;
        }
        // The measure tool: two points measured, or a rounded rectangle's arc clicked.
        "measure" | "inspect" => {
            app.new_file();
            app.left = LeftForm::None;
            let (w, h) = (app.doc.job.width, app.doc.job.height);
            app.doc.add_vector(vec![geom::Path::closed(geom::rect([w / 2.0, h / 2.0], w * 0.6, h * 0.5, w * 0.08))], app::Prim::Free);
            app.tool = app::Tool2::Measure;
            if state == "measure" {
                app.measure.line = Some(([w * 0.2, h * 0.25], [w * 0.8, h * 0.75]));
                // The pointer near the rectangle's bottom left, where it catches.
                app.view2d.cursor = Some([w * 0.2 + w * 0.08 + 0.5, h * 0.25 + 0.5]);
                app.measure.cursor = app.view2d.cursor;
            } else {
                app.measure.mode = drawing::measure::MeasureMode::Shape;
                let path = app.doc.vectors[0].paths[0].clone();
                // The edge in the middle of the top right rounded corner.
                let target = [
                    w / 2.0 + w * 0.3 - w * 0.08 + w * 0.08 * std::f64::consts::FRAC_1_SQRT_2,
                    h / 2.0 + h * 0.25 - w * 0.08 + w * 0.08 * std::f64::consts::FRAC_1_SQRT_2,
                ];
                let n = path.pts.len();
                let edge = (0..n)
                    .min_by(|&i, &j| {
                        geom::dist2_seg(target, path.pts[i], path.pts[(i + 1) % n]).total_cmp(&geom::dist2_seg(
                            target,
                            path.pts[j],
                            path.pts[(j + 1) % n],
                        ))
                    })
                    .unwrap_or(0);
                app.measure.inspected = Some(drawing::measure::Inspected { vector: app.doc.vectors[0].id, path: 0, edge });
            }
        }
        "circle" => {
            app.new_file();
            circle(app);
            let mut f = DrawForm::new(DrawKind::Circle, &app.doc.job);
            f.c = [4.3034, 5.9983];
            f.r = 1.2;
            app.left = LeftForm::Draw(f);
            app.right_open = true;
            app.right = RightMode::List;
        }
        "picturehandles" => {
            app.new_file();
            app.place_bitmap("photo".into(), "photo".into(), demo_picture());
            app.doc.bitmaps[0].width = 5.0;
            app.doc.bitmaps[0].at = [2.5, 3.0];
            app.doc.bitmaps[0].angle = 20.0;
            app.doc.bitmaps[0].fade = 0.2;
            app.pictures.chosen = Some(0);
            app.left = LeftForm::None;
        }
        "spelling" => {
            app.new_file();
            app.start_draw(app::DrawKind::Text);
            if let LeftForm::Draw(f) = &mut app.left {
                f.text = "Attelier de mennuiserie".into();
            }
        }
        "turnedbox" => {
            app.new_file();
            app.left = LeftForm::None;
            let id = app.doc.add_vector(vec![geom::Path::closed(geom::rect([5.0, 5.0], 5.0, 2.5, 0.0))], Prim::Free);
            app.selected = vec![id];
            app.turn_selected(25.0);
            app.handles_on = Some(vec![id]);
            app.start_xform(app::Xform::Scale);
        }
        "gridspacing" => {
            app.new_file();
            app.left = LeftForm::None;
            circle(app);
            app.view2d.grid = true;
            app.view2d.snap = true;
            app.view2d.grid_spacing = 0.5;
        }
        "railpairs" => {
            app.new_file();
            app.left = LeftForm::None;
            // Two frames swept at once: two pairs of closed rails, one moulding.
            let rect = |c: [f64; 2], w: f64, h: f64| geom::Path::closed(geom::rect(c, w, h, 0.0));
            let o1 = app.doc.add_vector(vec![rect([3.0, 5.0], 4.0, 6.0)], Prim::Free);
            let i1 = app.doc.add_vector(vec![rect([3.0, 5.0], 2.6, 4.6)], Prim::Free);
            let o2 = app.doc.add_vector(vec![rect([7.5, 5.0], 4.0, 4.0)], Prim::Free);
            let i2 = app.doc.add_vector(vec![rect([7.5, 5.0], 2.6, 2.6)], Prim::Free);
            let moulding = app.doc.add_vector(
                vec![geom::Path::open(vec![[1.0, 9.6], [1.2, 9.75], [1.5, 9.8], [1.7, 9.95], [2.0, 9.98], [2.4, 9.9], [2.6, 9.6]])],
                Prim::Free,
            );
            app.selected = vec![o1, i1, moulding];
            app.open_two_rail_sweep();
            if let Some(mut f) = app.model_tools.sweep.clone() {
                f.rails.extend([o2, i2]);
                app.two_rail_sweep(&f);
                app.model_tools.sweep = Some(f);
            }
            app.selected.clear();
            app.left_tab = app::LeftTab::Modeling;
            app.view3d = true;
            app.cam =
                model::view3d::Camera { yaw: 25f32.to_radians(), tilt: 45f32.to_radians(), zoom: 1.3, pan: egui::Vec2::ZERO, flat: false };
        }
        "railsweep" => {
            app.new_file();
            app.left = LeftForm::None;
            // A frame: two closed rails, a moulding's cross section, the middle filled.
            let outer = app.doc.add_vector(vec![geom::Path::closed(geom::rect([5.0, 5.0], 8.0, 6.0, 0.0))], Prim::Free);
            let inner = app.doc.add_vector(vec![geom::Path::closed(geom::rect([5.0, 5.0], 6.0, 4.0, 0.0))], Prim::Free);
            let moulding = app.doc.add_vector(
                vec![geom::Path::open(vec![[1.0, 8.6], [1.2, 8.75], [1.5, 8.8], [1.7, 9.05], [2.0, 9.1], [2.4, 8.95], [2.6, 8.6]])],
                Prim::Free,
            );
            app.selected = vec![outer, inner, moulding];
            app.open_two_rail_sweep();
            if let Some(mut f) = app.model_tools.sweep.clone() {
                f.fill_centre = true;
                app.two_rail_sweep(&f);
                app.model_tools.sweep = Some(f);
            }
            app.left_tab = app::LeftTab::Modeling;
            app.view3d = true;
            app.cam =
                model::view3d::Camera { yaw: 25f32.to_radians(), tilt: 45f32.to_radians(), zoom: 1.3, pan: egui::Vec2::ZERO, flat: false };
        }
        "kerning" => {
            app.new_file();
            app.left = LeftForm::None;
            let mut style = fonts::TextStyle::default();
            let text = "WAVE\nWOOD";
            // A few clicks between the letters, as one would: W and A closer, A and V closer, the lines closer.
            for gap in [fonts::TextGap::Letter(1), fonts::TextGap::Letter(1), fonts::TextGap::Letter(2), fonts::TextGap::Line(1)] {
                fonts::adjust_gap(text, 1.4, [2.0, 6.0], &mut style, gap, false, true);
            }
            let plain = Prim::Text { at: [2.0, 9.0], height: 1.4, text: "WAVE".into(), style: fonts::TextStyle::default() };
            app.doc.add_vector(plain.paths(), plain);
            let prim = Prim::Text { at: [2.0, 6.0], height: 1.4, text: text.into(), style };
            let id = app.doc.add_vector(prim.paths(), prim);
            app.selected = vec![id];
        }
        "upright" => {
            app.new_file();
            let prim = Prim::Text {
                at: [5.0, 8.5],
                height: 1.0,
                text: "BOIS\nFER".into(),
                style: fonts::TextStyle { vertical: true, ..Default::default() },
            };
            app.doc.add_vector(prim.paths(), prim);
            let mut f = DrawForm::new(DrawKind::Text, &app.doc.job);
            f.text = "BOIS\nFER".into();
            f.text_style = fonts::TextStyle { vertical: true, ..Default::default() };
            app.left = LeftForm::Draw(f);
        }
        "textfit" => {
            app.new_file();
            let plate = app.doc.add_vector(
                vec![geom::Path::closed(geom::rect([5.0, 5.0], 8.0, 3.0, 0.4))],
                Prim::Rect { c: [5.0, 5.0], w: 8.0, h: 3.0, corner: 0.4 },
            );
            app.selected = vec![plate];
            let mut f = DrawForm::new(DrawKind::Text, &app.doc.job);
            f.text = "Atelier".into();
            f.fill_percent = 85.0;
            if let Some((at, height)) = fonts::fit_in_box(&f.text, &f.text_style, [1.0, 3.5], [9.0, 6.5], f.fill_percent) {
                f.c = at;
                f.text_height = height;
            }
            app.left = LeftForm::Draw(f);
        }
        "fonts" | "fonts-symbols" => {
            app.new_file();
            let started = crate::platform::Instant::now();
            let installed = fonts::families();
            eprintln!("{} font families found in {:?}", installed.len(), started.elapsed());
            let system = ["Acens", "DejaVu Serif", "DejaVu Sans"]
                .iter()
                .find(|n| installed.iter().any(|f| f.name == **n))
                .map_or(String::new(), |n| n.to_string());
            let lines = [
                (8.0, fonts::TextStyle::default(), "Burin"),
                (5.5, fonts::TextStyle { font: "Single Line Sans".into(), ..Default::default() }, "Single line"),
                (3.0, fonts::TextStyle { font: "Single Line Script".into(), italic: false, ..Default::default() }, "Script"),
                (0.8, fonts::TextStyle { font: system.clone(), bold: true, ..Default::default() }, "Bois & Fer"),
            ];
            for (y, style, text) in lines {
                let prim = Prim::Text { at: [1.0, y], height: 1.2, text: text.into(), style };
                app.doc.add_vector(prim.paths(), prim);
            }
            let mut f = DrawForm::new(DrawKind::Text, &app.doc.job);
            f.text = "Bois & Fer".into();
            app.open_font_list = Some(if state == "fonts-symbols" { "Awesome".into() } else { String::new() });
            f.text_style = fonts::TextStyle { font: system, bold: true, ..Default::default() };
            app.left = LeftForm::Draw(f);
        }
        "trim_before" | "trim_after" => {
            use drawing::constraints::{DimMode, Elem, Kind};
            app.new_file();
            app.left = LeftForm::None;
            let plate = app.doc.add_vector(
                vec![geom::Path::closed(geom::rect([5.0, 5.0], 6.0, 4.0, 0.0))],
                Prim::Rect { c: [5.0, 5.0], w: 6.0, h: 4.0, corner: 0.0 },
            );
            app.doc.add_vector(vec![geom::Path::open(vec![[5.0, 1.5], [5.0, 8.5]])], Prim::Free);
            app.add_constraint(Kind::Fixed, vec![Elem::Node { v: plate, path: 0, node: 0 }]);
            app.make_dimension(&[Elem::Seg { v: plate, path: 0, seg: 0 }], DimMode::Smart);
            app.make_dimension(&[Elem::Seg { v: plate, path: 0, seg: 1 }], DimMode::Smart);
            app.dim.edit = None;
            app.selected.clear();
            app.start_xform(app::Xform::Trim);
            if state == "trim_after" {
                app.trim_at([6.5, 3.0], 0.1, false);
            }
        }
        "tee_before" | "tee_after" => {
            use drawing::constraints::{DimMode, Elem, Kind};
            app.new_file();
            app.left = LeftForm::None;
            let mut rect_at = |c: [f64; 2], w: f64, h: f64| {
                app.doc.add_vector(vec![geom::Path::closed(geom::rect(c, w, h, 0.0))], Prim::Rect { c, w, h, corner: 0.0 })
            };
            let base = rect_at([5.0, 3.0], 6.0, 2.0);
            let post = rect_at([5.0, 5.5], 2.0, 5.0);
            app.add_constraint(Kind::Fixed, vec![Elem::Node { v: base, path: 0, node: 0 }]);
            app.make_dimension(&[Elem::Seg { v: base, path: 0, seg: 0 }], DimMode::Smart);
            app.make_dimension(&[Elem::Seg { v: base, path: 0, seg: 1 }], DimMode::Smart);
            app.make_dimension(&[Elem::Seg { v: post, path: 0, seg: 2 }], DimMode::Smart);
            app.dim.edit = None;
            app.trim_at([5.0, 4.0], 0.05, false);
            app.trim_at([5.0, 3.0], 0.05, false);
            app.rejoin_all(0.01);
            app.maintain_constraints();
            app.drop_stale_envelope();
            if state == "tee_after" {
                let i = app
                    .doc
                    .constraints
                    .iter()
                    .position(|c| c.kind == Kind::Distance && c.items.iter().any(|e| e.vector_id() == post))
                    .unwrap();
                app.set_dimension(i, 3.5);
            }
            app.selected.clear();
            app.start_constraint_form();
        }
        "sweep" => {
            app.new_file();
            app.left = LeftForm::None;
            for y in [3.0, 4.5, 6.0, 7.5] {
                app.doc.add_vector(vec![geom::Path::open(vec![[1.0, y], [9.0, y]])], Prim::Free);
            }
            app.doc.add_vector(vec![geom::Path::open(vec![[5.0, 1.0], [5.0, 9.0]])], Prim::Free);
            app.selected.clear();
            app.start_xform(app::Xform::Trim);
            for y in [3.0, 4.5, 6.0] {
                app.trim_at([7.0, y], 0.05, false);
            }
        }
        "editcircle" => {
            app.new_file();
            app.confirm_job();
            let circle = Prim::Circle { c: [4.0, 6.0], r: 1.5 };
            let id = app.doc.add_vector(circle.paths(), circle);
            app.selected = vec![id];
            app.start_draw(DrawKind::Circle);
        }
        "editpolygon" => {
            app.new_file();
            app.confirm_job();
            let hexagon = Prim::Polygon { c: [6.0, 4.0], r: 2.0, sides: 6 };
            let id = app.doc.add_vector(hexagon.paths(), hexagon);
            app.selected = vec![id];
            app.edit_selected_shape();
        }
        "trace" | "traced" => {
            app.new_file();
            app.left = LeftForm::None;
            app.place_bitmap("sample.png".into(), "sample".into(), demo_picture());
            app.start_trace();
            if let LeftForm::Trace(f) = &mut app.left {
                f.color = true;
            }
            if state == "traced" {
                let mut f = drawing::bitmap::TraceForm { color: true, ..drawing::bitmap::TraceForm::new() };
                f.sorted = Some(drawing::bitmap::sort_colors(&demo_picture(), 4));
                f.ticked = vec![true, true, true, false];
                app.apply_trace(&f);
                app.selected.clear();
            }
        }
        "distort" | "distorted" => {
            app.new_file();
            app.left = LeftForm::None;
            let text = Prim::Text { at: [2.2, 4.0], height: 1.6, text: "Burin".into(), style: Default::default() };
            let word = app.doc.add_vector(text.paths(), text);
            app.selected = vec![word];
            app.start_xform(app::Xform::Distort);
            if state == "distorted" {
                app.apply_envelope(drawing::distort::EnvelopeKind::BoundingBox);
                let c = app.envelope.as_ref().unwrap().corners;
                app.move_envelope_corner(2, [c[2][0] + 0.5, c[2][1] + 2.2]);
                app.move_envelope_corner(3, [c[3][0] - 0.5, c[3][1] + 0.6]);
                app.selected = vec![word];
            }
        }
        "grid" | "grid3d" => {
            app.new_file();
            app.left = LeftForm::None;
            circle(app);
            app.selected.clear();
            app.view2d.grid = true;
            app.view3d = state == "grid3d";
        }
        "sketch" => {
            use drawing::constraints::{DimMode, Elem, Kind};
            app.new_file();
            app.left = LeftForm::None;
            app.right_open = false;
            // Sized for the job's units, so it shows at a readable size.
            let k = if app.doc.job.units == app::Units::Mm { 40.0 } else { 1.0 };
            let plate = app.doc.add_vector(
                vec![geom::Path::closed(geom::rect([5.0 * k, 5.0 * k], 7.0 * k, 5.0 * k, 0.0))],
                Prim::Rect { c: [5.0 * k, 5.0 * k], w: 7.0 * k, h: 5.0 * k, corner: 0.0 },
            );
            let (c, r) = ([5.0 * k, 5.0 * k], 1.0 * k);
            let hole = app.doc.add_vector(vec![geom::Path::closed(geom::circle(c, r))], Prim::Circle { c, r });
            app.doc.new_construction = true;
            let axis = app.doc.add_vector(vec![geom::Path::open(vec![[5.0 * k, 1.5 * k], [5.0 * k, 8.5 * k]])], Prim::Free);
            app.doc.new_construction = false;
            let side = |seg| Elem::Seg { v: plate, path: 0, seg };
            app.add_constraint(Kind::Fixed, vec![Elem::Node { v: plate, path: 0, node: 0 }]);
            app.make_dimension(&[side(0)], DimMode::Smart);
            app.make_dimension(&[side(1)], DimMode::Smart);
            app.make_dimension(&[Elem::Round { v: hole }], DimMode::Smart);
            app.add_constraint(Kind::Vertical, vec![Elem::Seg { v: axis, path: 0, seg: 0 }]);
            app.add_constraint(Kind::PointOnLine, vec![Elem::Centre { v: hole }, Elem::Seg { v: axis, path: 0, seg: 0 }]);
            app.dim.edit = None;
            app.selected.clear();
            app.start_constraint_form();
            app.rules.open = std::env::var_os("BURIN_RULES").is_some();
            if app.rules.open {
                app.selected = vec![plate];
            }
        }
        "similar" | "rules" | "paths2d" => {
            app.new_file();
            app.left = LeftForm::None;
            app.right_open = true;
            let mut holes = Vec::new();
            for (i, c) in [[2.0, 2.0], [8.0, 2.0], [2.0, 8.0], [8.0, 8.0]].into_iter().enumerate() {
                let r = if i < 4 { 0.08 } else { 0.2 };
                holes.push(app.doc.add_vector(vec![geom::Path::closed(geom::circle(c, r))], Prim::Circle { c, r }));
            }
            let plate = app.doc.add_vector(
                vec![geom::Path::closed(geom::rect([5.0, 5.0], 8.0, 8.0, 0.0))],
                Prim::Rect { c: [5.0, 5.0], w: 8.0, h: 8.0, corner: 0.0 },
            );
            let (c, r) = ([5.0, 5.0], 1.5);
            let big = app.doc.add_vector(vec![geom::Path::closed(geom::circle(c, r))], Prim::Circle { c, r });
            match state {
                "similar" => {
                    app.selected = vec![holes[0]];
                    app.start_xform(app::Xform::Bulk);
                    app.select_similar(0.01);
                }
                "rules" => {
                    use drawing::constraints::{Elem, Kind};
                    let round = |v| Elem::Round { v };
                    app.add_constraint(Kind::Equal, vec![round(holes[0]), round(holes[1])]);
                    app.add_constraint(Kind::Equal, vec![round(holes[1]), round(holes[2])]);
                    app.add_constraint(Kind::Diameter, vec![round(big)]);
                    app.add_constraint(Kind::Coincident, vec![Elem::Node { v: plate, path: 0, node: 0 }, Elem::Centre { v: holes[0] }]);
                    app.selected.clear();
                    app.start_constraint_form();
                }
                _ => {
                    app.selected = vec![big];
                    app.start_op(cam::toolpath::OpKind::Pocket);
                    app.calculate_op();
                    app.view3d = false;
                    app.right = RightMode::List;
                    app.selected = vec![plate];
                    app.start_op(cam::toolpath::OpKind::Profile);
                    app.calculate_op();
                    app.view3d = false;
                    app.right = RightMode::List;
                }
            }
        }
        "move" | "align" | "array" | "lines" | "validate" | "dimension" => {
            app.new_file();
            circle(app);
            app.right_open = true;
            app.left = LeftForm::None;
            match state {
                "move" => app.start_xform(app::Xform::Move),
                "align" => app.start_xform(app::Xform::Align),
                "array" => app.start_xform(app::Xform::BlockCopy),
                "validate" => {
                    app.start_xform(app::Xform::Validate);
                    app.validate();
                }
                "dimension" => app.start_xform(app::Xform::Dimension),
                _ => app.left = LeftForm::Draw(DrawForm::new(DrawKind::Polyline, &app.doc.job)),
            }
        }
        // A shape selected for moving beside one selected for resizing can't be shown at once: this is the second.
        "handles" => {
            app.new_file();
            app.left = LeftForm::None;
            app.screen = app::Screen::Work;
            let id = app.doc.add_vector(
                vec![geom::Path::closed(geom::rect([4.0, 5.0], 4.0, 3.0, 0.2))],
                Prim::Rect { c: [4.0, 5.0], w: 4.0, h: 3.0, corner: 0.2 },
            );
            app.selected = vec![id];
            app.handles_on = Some(vec![id]);
        }
        "dimension-handles" => {
            app.new_file();
            app.left = LeftForm::None;
            app.screen = app::Screen::Work;
            app.doc.add_vector(
                vec![geom::Path::closed(geom::rect([4.0, 5.0], 4.0, 3.0, 0.0))],
                Prim::Rect { c: [4.0, 5.0], w: 4.0, h: 3.0, corner: 0.0 },
            );
            let mut f = app::XformForm::new(app::Xform::Dimension, &app.doc.job);
            (f.size, f.distance) = (0.35, 0.8);
            app.add_dimension([2.0, 6.5], [6.0, 6.5], drawing::edit::DimKind::Length, &f);
        }
        // A text on an arch, slid along it, its settings open.
        "text-on-curve" => {
            app.new_file();
            app.left = LeftForm::None;
            app.screen = app::Screen::Work;
            let arch = geom::Path::open(geom::circle([6.0, 4.0], 4.0).into_iter().filter(|p| p[1] >= 4.0).collect());
            let curve = app.doc.add_vector(vec![arch], Prim::Free);
            let prim = Prim::Text { at: [1.0, 1.0], height: 1.0, text: "Burin".into(), style: Default::default() };
            let text = app.doc.add_vector(prim.paths(), prim);
            app.selected = vec![text, curve];
            app.start_xform(app::Xform::TextOnCurve);
            if let LeftForm::Xform(f) = &mut app.left {
                f.curve_share = Some(0.4);
            }
            app.apply_xform();
        }
        "rotate" => {
            app.load_sample();
            app.view3d = false;
            app.right = RightMode::List;
            let id = app.doc.vectors[0].id;
            app.selected = vec![id];
            app.handles_on = Some(vec![id]);
        }
        "pencil" => {
            app.new_file();
            app.place_bitmap("photo".into(), "photo".into(), demo_picture());
            app.left = app::LeftForm::None;
            app.tool = app::Tool2::Pencil;
            app.pencil.stroke = (0..=120)
                .map(|i| [100.0 + i as f64 * 3.0, 200.0 + (i as f64 * 0.08).sin() * 60.0 + if i % 3 == 0 { 0.8 } else { 0.0 }])
                .collect();
        }
        "anchors" => {
            app.new_file();
            app.left = app::LeftForm::None;
            app.tool = app::Tool2::Pencil;
            app.pencil.stroke = (0..=120)
                .map(|i| [100.0 + i as f64 * 3.0, 200.0 + (i as f64 * 0.08).sin() * 60.0 + if i % 3 == 0 { 0.8 } else { 0.0 }])
                .collect();
            // At the zoom the window will show, as when drawn by hand.
            app.view2d.scale = 0.92;
            app.finish_pencil(false);
            app.tool = app::Tool2::Nodes;
            if let Some(id) = app.selected.first().copied() {
                app.picked_nodes = vec![(id, 2)];
            }
        }
        // The 3D shape form open on a selected circle.
        "shapeform" => {
            app.new_file();
            app.left = LeftForm::None;
            let disc = app.doc.add_vector(vec![geom::Path::closed(geom::circle([5.0, 5.0], 2.0))], Prim::Free);
            app.selected = vec![disc];
            app.open_shape_form(None);
            if let LeftForm::Shape(mut f) = app.left.clone() {
                f.base = 0.1;
                app.left = LeftForm::Shape(f);
            }
        }
        // A smooth 3D shape that fades to one side, its handles in the 3D view.
        "shape-handles" => {
            app.new_file();
            app.left = LeftForm::None;
            app.screen = app::Screen::Work;
            let oval = app.doc.add_vector(vec![geom::Path::closed(geom::ellipse([5.0, 5.0], 3.6, 2.6))], Prim::Free);
            app.selected = vec![oval];
            app.make_shape(model3d::relief::Profile::Round, Some(model3d::shaping::Curve::Smooth));
            let fade = Some(model3d::shaping::Fade { dir: 20.0, left: 0.35 });
            app.doc.components[0].height = 0.4;
            app.doc.components[0].shaping =
                model3d::shaping::Shaping { curve: Some(model3d::shaping::Curve::Smooth), fade, ..Default::default() }.boxed();
            app.model_dirty = true;
            app.cam = model::view3d::Camera { zoom: 1.0, ..model::view3d::Camera::look(-30.0, 60.0) };
        }
        "varshape" => {
            app.new_file();
            let _ = app.set_variables(vec![
                formula::Variable { name: "len".into(), value: 200.0 },
                formula::Variable { name: "margin".into(), value: 40.0 },
            ]);
            app.start_draw(app::DrawKind::Rect);
            if let LeftForm::Draw(f) = &mut app.left {
                f.anchor = app::Datum::BottomLeft;
                f.formulas.insert("w".into(), "{len}".into());
                f.formulas.insert("h".into(), "{len}/2".into());
                f.formulas.insert("x".into(), "{margin}".into());
                f.formulas.insert("y".into(), "{margin}".into());
                (f.w, f.h) = (200.0, 100.0);
                f.c = [140.0, 90.0];
            }
            app.apply_draw();
            let _ = app.set_variables(vec![
                formula::Variable { name: "len".into(), value: 300.0 },
                formula::Variable { name: "margin".into(), value: 40.0 },
            ]);
            let id = app.doc.vectors[0].id;
            app.selected = vec![id];
            app.start_draw(app::DrawKind::Rect);
        }
        "varcopy" => {
            app.new_file();
            app.left = LeftForm::None;
            let _ = app.set_variables(vec![formula::Variable { name: "a".into(), value: 40.0 }]);
            let mut f = app::DrawForm::new(app::DrawKind::Rect, &app.doc.job);
            (f.w, f.h, f.c) = (40.0, 30.0, [80.0, 300.0]);
            f.formulas.insert("w".into(), "{a}".into());
            app.left = LeftForm::Draw(f);
            app.apply_draw();
            app.left = LeftForm::None;
            let rect = app.doc.vectors[0].id;
            let label = Prim::Text { at: [62.0, 270.0], height: 10.0, text: "##nom## {a}".into(), style: Default::default() };
            let text = app.doc.add_vector(label.paths(), label);
            app.selected = vec![rect, text];
            // Grouped, as a frame and its text often are (the person's report, picture 28).
            app.group_selected();
            app.open_var_copy();
            if let Some(f) = app.var_copy.as_mut() {
                f.steps = vec![("a".into(), 10.0)];
                f.data = "nom;prenom\nMartin;Anne\nDurand;Paul\nPetit;Lea\n".into();
                (f.cols, f.rows, f.dx, f.dy, f.use_offset) = (3, 2, 110.0, 80.0, true);
            }
            if let Some(f) = app.var_copy.clone() {
                let _ = app.make_var_copies(&f);
            }
            app.var_copy = app.var_copy.take();
            app.open_var_copy();
            if let Some(f) = app.var_copy.as_mut() {
                f.steps = vec![("a".into(), 10.0)];
                f.data = "nom;prenom\nMartin;Anne\nDurand;Paul\nPetit;Lea\n".into();
            }
        }
        "anglearc" => {
            use drawing::constraints::{Elem, Kind};
            app.new_file();
            app.left = LeftForm::None;
            let k = if app.doc.job.units == app::Units::Mm { 40.0 } else { 1.0 };
            let a = app.doc.add_vector(vec![geom::Path::open(vec![[3.0 * k, 6.0 * k], [9.0 * k, 6.0 * k]])], Prim::Free);
            let b = app.doc.add_vector(vec![geom::Path::open(vec![[3.0 * k, 1.0 * k], [3.0 * k, 6.0 * k]])], Prim::Free);
            let c = app.doc.add_vector(vec![geom::Path::open(vec![[10.0 * k, 2.0 * k], [13.0 * k, 7.0 * k]])], Prim::Free);
            let d = app.doc.add_vector(vec![geom::Path::open(vec![[10.0 * k, 2.0 * k], [14.0 * k, 2.5 * k]])], Prim::Free);
            let seg = |v| Elem::Seg { v, path: 0, seg: 0 };
            app.add_constraint(Kind::Angle, vec![seg(a), seg(b)]);
            app.add_constraint(Kind::Angle, vec![seg(c), seg(d)]);
            app.selected.clear();
        }
        "sketchcard" => {
            app.new_file();
            app.left = LeftForm::None;
            let (w, h) = (app.doc.job.width, app.doc.job.height);
            let id = app.doc.add_vector(vec![geom::Path::closed(geom::rect([w * 0.4, h * 0.5], w / 4.0, h / 4.0, 0.0))], Prim::Free);
            app.selected = vec![id];
            app.handles_on = Some(vec![id]);
            app.set_rotation_centre(Some([w * 0.4 + w / 8.0, h * 0.5 + h / 8.0]));
            app.keep_rotate_centre = true;
            app.left_tab = app::LeftTab::Drawing;
        }
        "guideprops" => {
            app.new_file();
            app.left = LeftForm::None;
            let (w, h) = (app.doc.job.width, app.doc.job.height);
            app.doc.add_vector(vec![geom::Path::closed(geom::rect([w * 0.5, h * 0.5], w / 3.0, h / 3.0, 0.0))], Prim::Free);
            app.doc.guides.push(drawing::snap::Guide::straight(false, h / 3.0));
            let mut g = drawing::snap::Guide::straight(true, w / 3.0);
            g.pivot = h / 3.0;
            g.set_angle(60.0);
            app.doc.guides.push(g);
            app.guide_form = Some(1);
        }
        _ => return false,
    }
    true
}

/// The 3D model, its components, textures and the carved preview. Returns whether `state` is one of them.
fn model_scenes(app: &mut App, state: &str) -> bool {
    match state {
        "smooth" => {
            app.load_sample();
            app.selected_comp = Some(0);
            app.model_tools.smooth = Some(model::modeltools::SmoothForm::default());
            app.view3d = false;
        }
        "modelimport" => {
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
        "boardpicture" => {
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
        "replacebelow" => {
            app.load_sample();
            app.selected_comp = Some(0);
            app.refresh_model();
            app.left_tab = crate::ui::app::LeftTab::Modeling;
            app.open_replace_below();
        }
        "modeltrim" => {
            app.load_sample();
            let cut = app.doc.add_vector(vec![geom::Path::closed(geom::rect([6.2, 6.0], 2.4, 5.0, 0.0))], Prim::Free);
            app.selected = vec![cut];
            app.selected_comp = Some(1);
            app.reset_component(true);
            app.selected_comp = Some(1);
            app.boundary_around_component();
            app.view3d = false;
        }
        "extrude" => {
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
            app.cam =
                model::view3d::Camera { yaw: 25f32.to_radians(), tilt: 45f32.to_radians(), zoom: 1.4, pan: egui::Vec2::ZERO, flat: false };
        }
        // Drawing in the 3D view, seen without perspective.
        "draw-in-3d" => {
            app.load_sample();
            app.view3d = true;
            app.shown.drawing3d = true;
            app.shown.flat = true;
            app.right = RightMode::List;
            app.doc.guides.push(drawing::snap::Guide::straight(true, 2.0));
            app.selected = app.doc.vectors.first().map(|v| v.id).into_iter().collect();
            app.handles_on = Some(app.selected.clone());
            app.doc.toolpaths.clear();
        }
        // The 3D model on two levels, the second clipped to a ring.
        "model-levels" => {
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
        "extrudecomp" => {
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
            app.cam =
                model::view3d::Camera { yaw: 25f32.to_radians(), tilt: 45f32.to_radians(), zoom: 1.4, pan: egui::Vec2::ZERO, flat: false };
        }
        "emboss" => {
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
            app.cam =
                model::view3d::Camera { yaw: 25f32.to_radians(), tilt: 50f32.to_radians(), zoom: 1.3, pan: egui::Vec2::ZERO, flat: false };
        }
        "sculpt" => {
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
            app.cam =
                model::view3d::Camera { yaw: 25f32.to_radians(), tilt: 45f32.to_radians(), zoom: 1.4, pan: egui::Vec2::ZERO, flat: false };
        }
        "relief" | "relief3d" => {
            app.new_file();
            app.confirm_job();
            app.open_relief_picture("sample.png".into(), &demo_picture());
            if state == "relief3d" {
                if let LeftForm::Relief(f) = app.left.clone() {
                    app.apply_relief(&f);
                }
            }
        }
        "flute" | "chamfer" => {
            app.new_file();
            app.confirm_job();
            let line = geom::Path::open(vec![[2.0, 2.0], [8.0, 8.0]]);
            let shape = app.doc.add_vector(vec![line], Prim::Free);
            app.selected = vec![shape];
            app.start_op(if state == "flute" { cam::toolpath::OpKind::Flute } else { cam::toolpath::OpKind::Chamfer });
        }
        // Thread milling round a half inch hole.
        "thread" => {
            app.new_file();
            app.confirm_job();
            let hole =
                app.doc.add_vector(vec![geom::Path::closed(geom::circle([5.0, 5.0], 0.25))], Prim::Circle { c: [5.0, 5.0], r: 0.25 });
            app.selected = vec![hole];
            app.start_op(cam::toolpath::OpKind::Thread);
        }
        // A photo V-carve of an invented picture (a shaded ball on a fading ground), calculated,
        // with its form open.
        "photo" | "photo3d" | "painted3d" | "plies3d" | "lithophane3d" | "engraving" | "engraving3d" => {
            app.new_file();
            app.confirm_job();
            if state == "lithophane3d" {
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
                if state.starts_with("engraving") {
                    if let RightMode::Op { op, .. } = &mut app.right {
                        if let Some(photo) = op.photo.as_mut() {
                            photo.sketch = true;
                        }
                        op.cut_depth = 0.03;
                        op.raster_angle = 45.0;
                    }
                }
                if state == "lithophane3d" {
                    // Light parts thin, so they glow.
                    if let RightMode::Op { op, .. } = &mut app.right {
                        if let Some(photo) = op.photo.as_mut() {
                            photo.light_deep = true;
                        }
                    }
                }
                app.calculate_op();
                // The same carving on a painted board, or on plies.
                if state == "painted3d" {
                    app.doc.job.layers = model3d::layers::BoardLayers::painted(app.doc.job.thickness);
                } else if state == "plies3d" {
                    app.doc.job.layers = model3d::layers::BoardLayers::laminated(app.doc.job.thickness / 2.0);
                } else if state == "lithophane3d" {
                    app.doc.job.layers = model3d::layers::BoardLayers::backlit(app.doc.job.thickness);
                }
                if state != "photo" && state != "engraving" {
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
        // A moulding with its profile picked first and its rail last: the profile is found anyway,
        // and the strip the rail carves shows on the drawing.
        "moulding" => {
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
        "sharp3d" | "sharp3dfar" | "toodeep" => {
            app.metric_by_default = true;
            app.new_file();
            app.confirm_job();
            let square = app.doc.add_vector(vec![geom::Path::closed(geom::rect([180.0, 210.0], 240.0, 180.0, 0.0))], Prim::Free);
            let round = app.doc.add_vector(vec![geom::Path::closed(geom::circle([440.0, 240.0], 90.0))], Prim::Free);
            let star = app.doc.add_vector(
                vec![geom::Path::closed(vec![[100.0, 40.0], [330.0, 60.0], [400.0, 30.0], [520.0, 110.0], [250.0, 95.0]])],
                Prim::Free,
            );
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
            if state == "toodeep" {
                app.view3d = false;
                app.right = RightMode::List;
                app.recalculate_all();
            } else {
                app.right = RightMode::Preview;
                app.view3d = true;
                app.preview(vec![0, 1, 2]);
                app.message = None;
                app.finish_preview();
                for t in &mut app.doc.toolpaths {
                    t.visible = false;
                }
                if state == "sharp3d" {
                    app.cam.zoom = 3.0;
                }
            }
        }
        "model" => {
            app.load_sample();
            app.right_open = true;
            app.right = RightMode::List;
            app.view3d = true;
        }
        "drawmoves" => {
            app.load_sample();
            app.view3d = true;
            app.right = RightMode::Preview;
            app.shown.block = true;
            app.shown.origin = true;
            app.shown.solid_previews = true;
        }
        "wavetexture" => {
            app.new_file();
            app.doc.job.units = app::Units::Mm;
            (app.doc.job.width, app.doc.job.height, app.doc.job.thickness) = (400.0, 300.0, 18.0);
            app.doc.add_vector(vec![geom::Path::closed(geom::rect([160.0, 160.0], 110.0, 90.0, 0.0))], app::Prim::Free);
            app.start_xform(app::Xform::WaveTexture);
            app.selected.clear();
        }
        "texture" => {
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
        "zeroplane" => {
            app.new_file();
            app.left = LeftForm::None;
            circle(app);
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
        "tiled" | "stacked" => {
            app.load_sample();
            app.selected.clear();
            app.view3d = false;
            app.tiled = Some(if state == "tiled" { app::Tiling::SideBySide } else { app::Tiling::Stacked });
        }
        "turnspin" => {
            app.new_file();
            let arc = app.doc.add_vector(
                vec![geom::Path { pts: vec![[2.0, 5.0], [3.0, 6.2], [5.0, 6.4], [7.0, 6.0], [8.0, 5.0]], closed: false }],
                Prim::Free,
            );
            app.selected = vec![arc];
            app.open_turn_spin();
            if let Some(form) = app.model_tools.turn {
                app.turn_spin(form);
            }
            app.view3d = true;
        }
        "distortcomp" => {
            app.load_sample();
            app.selected.clear();
            app.selected_comp = Some(1);
            app.start_xform(app::Xform::Distort);
            app.selected_comp = Some(1);
            app.apply_envelope(drawing::distort::EnvelopeKind::BoundingBox);
            if let Some(c) = app.envelope.as_ref().map(|e| e.corners[2]) {
                app.move_envelope_corner(2, [c[0] + 2.0, c[1] + 1.0]);
            }
            app.view3d = false;
        }
        "draftmodel" => {
            app.load_sample();
            app.view3d = false;
            app.open_draft_model();
        }
        "slicemodel" => {
            app.load_sample();
            app.view3d = false;
            app.doc.job.thickness = 0.12;
            app.open_slice_model();
        }
        "offsetmodel" => {
            app.load_sample();
            app.view3d = false;
            app.open_offset_model();
        }
        "splitcomp" => {
            app.load_sample();
            let line = app.doc.add_vector(vec![geom::Path { pts: vec![[5.0, 2.0], [5.0, 9.9]], closed: false }], Prim::Free);
            app.selected = vec![line];
            app.selected_comp = Some(1);
            app.split_component();
            app.model_dirty = true;
            app.view3d = false;
        }
        "texturesum" => {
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
        "shadows" => {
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
        // A 6 mm tab with a 6 mm tool, and the same tool stopping only 6 mm apart as it used to.
        "tabs" => tab_demo(app, 6.0),
        "tabs-before" => tab_demo(app, 0.001),
        "carved" => {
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
        _ => return false,
    }
    true
}

/// Toolpath settings and their lists. Returns whether `state` is one of them.
fn toolpath_scenes(app: &mut App, state: &str) -> bool {
    match state {
        "adaptive" => {
            app.new_file();
            app.left = LeftForm::None;
            // An L-shaped pocket cleared adaptively with a quarter inch cutter.
            let shape = geom::Path::closed(vec![[2.0, 2.0], [8.0, 2.0], [8.0, 4.5], [4.5, 4.5], [4.5, 8.0], [2.0, 8.0]]);
            app.doc.add_vector(vec![shape.clone()], Prim::Free);
            let machine = app.doc.machine_on_job();
            let size = cam::toolpath::JobSize { width: app.doc.job.width, height: app.doc.job.height, thickness: app.doc.job.thickness };
            let tool = cam::toolpath::default_tools()
                .into_iter()
                .find(|t| !t.metric && t.kind == model3d::relief::ToolKind::EndMill)
                .expect("an end mill in inches");
            let mut op = cam::toolpath::blank_op(cam::toolpath::OpKind::Pocket, "Adaptive Pocket".into(), tool, 0.25, vec![shape]);
            op.adaptive = true;
            op.ramp = true;
            op.ramp_kind = cam::toolpath::RampKind::Spiral;
            let moves = cam::toolpath::generate(&op, machine, &size, None).expect("the demo's toolpath");
            app.keep_calculated(vec![(op, std::sync::Arc::new(moves))], None);
            app.message = None;
            app.selected.clear();
        }
        "restpocket" => {
            app.new_file();
            app.left = LeftForm::None;
            // A room with a narrow slot: a 1 inch tool clears the room, a 1/8 inch one the rest.
            let shape =
                geom::Path::closed(vec![[2.0, 2.0], [7.0, 2.0], [7.0, 6.0], [4.8, 6.0], [4.8, 8.5], [4.2, 8.5], [4.2, 6.0], [2.0, 6.0]]);
            app.doc.add_vector(vec![shape.clone()], Prim::Free);
            let machine = app.doc.machine_on_job();
            let size = cam::toolpath::JobSize { width: app.doc.job.width, height: app.doc.job.height, thickness: app.doc.job.thickness };
            let mut small = cam::toolpath::default_tools()
                .into_iter()
                .find(|t| !t.metric && t.kind == model3d::relief::ToolKind::EndMill)
                .expect("an end mill in inches");
            small.dia = 0.125;
            small.name = "End Mill (1/8 inch)".into();
            let mut big = small.clone();
            big.dia = 1.0;
            big.name = "End Mill (1 inch)".into();
            let mut clear =
                cam::toolpath::blank_op(cam::toolpath::OpKind::Pocket, "Pocket [Clear]".into(), big.clone(), 0.25, vec![shape.clone()]);
            clear.clearance_tool = None;
            let mut rest = cam::toolpath::blank_op(cam::toolpath::OpKind::Pocket, "Pocket".into(), small, 0.25, vec![shape]);
            rest.clearance_tool = Some(big);
            rest.rest_only = true;
            let a = cam::toolpath::generate(&clear, machine, &size, None).expect("the demo's toolpath");
            let b = cam::toolpath::generate(&rest, machine, &size, None).expect("the demo's toolpath");
            app.keep_calculated(vec![(clear, std::sync::Arc::new(a)), (rest, std::sync::Arc::new(b))], None);
            app.message = None;
            app.view3d = true;
            app.preview(vec![0, 1]);
            app.finish_preview();
            app.cam =
                model::view3d::Camera { yaw: 0f32.to_radians(), tilt: 70f32.to_radians(), zoom: 1.6, pan: egui::Vec2::ZERO, flat: false };
        }
        // Three clearing steps in a room with two slots: a 1 inch tool clears the room, a 3/8 inch
        // one the wide slot, the 1/8 inch toolpath tool the narrow one; the form lists them.
        "pocketchain" => {
            app.new_file();
            app.left = LeftForm::None;
            let shape = geom::Path::closed(vec![
                [2.0, 2.0],
                [7.0, 2.0],
                [7.0, 6.0],
                [6.0, 6.0],
                [6.0, 8.5],
                [5.5, 8.5],
                [5.5, 6.0],
                [3.6, 6.0],
                [3.6, 8.5],
                [3.4, 8.5],
                [3.4, 6.0],
                [2.0, 6.0],
            ]);
            app.doc.add_vector(vec![shape.clone()], Prim::Free);
            let machine = app.doc.machine_on_job();
            let size = cam::toolpath::JobSize { width: app.doc.job.width, height: app.doc.job.height, thickness: app.doc.job.thickness };
            let mut small = cam::toolpath::default_tools()
                .into_iter()
                .find(|t| !t.metric && t.kind == model3d::relief::ToolKind::EndMill)
                .expect("an end mill in inches");
            small.dia = 0.125;
            small.name = "End Mill (1/8 inch)".into();
            let (mut big, mut mid) = (small.clone(), small.clone());
            (big.dia, big.name, mid.dia, mid.name) = (1.0, "End Mill (1 inch)".into(), 0.375, "End Mill (3/8 inch)".into());
            let mut own = cam::toolpath::blank_op(cam::toolpath::OpKind::Pocket, "Pocket".into(), small, 0.25, vec![shape]);
            own.clearance_tool = Some(big.clone());
            own.more_clearance = vec![mid.clone()];
            let chain = own.clearing_chain();
            let mut ops: Vec<cam::toolpath::Op> = chain
                .iter()
                .enumerate()
                .map(|(k, t)| {
                    let mut o = own.clone();
                    (o.clearance_tool, o.more_clearance, o.tool, o.name) =
                        (None, Vec::new(), t.clone(), format!("Pocket [Clear {}: {}]", k + 1, t.name));
                    if k > 0 {
                        (o.rest_only, o.clearance_tool) = (true, Some(chain[k - 1].clone()));
                    }
                    o
                })
                .collect();
            own.rest_only = true;
            ops.push(own.clone());
            let made: Vec<(cam::toolpath::Op, std::sync::Arc<Vec<cam::toolpath::Move>>)> = ops
                .into_iter()
                .map(|o| {
                    let m = cam::toolpath::generate(&o, machine, &size, None).expect("the demo's toolpath");
                    (o, std::sync::Arc::new(m))
                })
                .collect();
            app.keep_calculated(made, None);
            app.message = None;
            app.view3d = true;
            app.preview(vec![0, 1, 2]);
            app.finish_preview();
            app.cam =
                model::view3d::Camera { yaw: 0f32.to_radians(), tilt: 70f32.to_radians(), zoom: 1.6, pan: egui::Vec2::ZERO, flat: false };
            app.show_advanced = true;
            app.right = RightMode::Op { op: Box::new(own), editing: Some(2), tab: 0, error: None };
        }
        "profile" | "op-shapes" => {
            app.new_file();
            app.left = LeftForm::None;
            circle(app);
            if state == "op-shapes" {
                // Holes of two sizes and a plate, the groups list open in the toolpath's form.
                for (i, c) in [[100.0, 100.0], [200.0, 100.0], [300.0, 100.0], [100.0, 300.0], [200.0, 300.0]].into_iter().enumerate() {
                    let r = if i < 3 { 4.0 } else { 6.0 };
                    app.doc.add_vector(vec![geom::Path::closed(geom::circle(c, r))], Prim::Circle { c, r });
                }
                let first = app.doc.vectors[app.doc.vectors.len() - 5].id;
                app.selected = vec![first];
                app.select_similar(0.01);
            }
            app.start_op(cam::toolpath::OpKind::Profile);
        }
        "3d" | "cut" => {
            app.new_file();
            app.left = LeftForm::None;
            circle(app);
            app.start_op(cam::toolpath::OpKind::Profile);
            app.calculate_op();
            if state == "cut" {
                app.preview(vec![0]);
                app.finish_preview();
                app.doc.toolpaths[0].visible = false;
            }
        }
        "allowance" => {
            app.new_file();
            app.left = LeftForm::None;
            app.right_open = true;
            circle(app);
            app.start_op(cam::toolpath::OpKind::Profile);
            // BURIN_ALLOWANCE and BURIN_SIDE (inside, on) show the other cases.
            let wanted = std::env::var("BURIN_ALLOWANCE").ok().and_then(|v| v.parse::<f64>().ok());
            let side = std::env::var("BURIN_SIDE").unwrap_or_default();
            if let RightMode::Op { op, .. } = &mut app.right {
                op.allowance = wanted.unwrap_or(if app.doc.job.units == app::Units::Mm { 0.3 } else { 0.01 });
                op.side = match side.as_str() {
                    "inside" => cam::toolpath::Side::Inside,
                    "on" => cam::toolpath::Side::On,
                    _ => op.side,
                };
            }
        }
        "progress" => {
            app.new_file();
            app.confirm_job();
            circle(app);
            let (send, messages) = std::sync::mpsc::channel::<toolpaths::recalc::Message>();
            let names = ["Outline 1", "Pocket 2", "Drilling 3"];
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(120));
                drop(send);
            });
            app.recalc = Some(toolpaths::recalc::Running {
                total: names.len(),
                results: Vec::new(),
                current: names[1].into(),
                messages,
                stop: Default::default(),
                started: crate::platform::Instant::now() - std::time::Duration::from_secs(3),
                finish: None,
                step: None,
                shown: 0,
            });
        }
        "toolrates" => {
            app.new_file();
            app.confirm_job();
            circle(app);
            app.right_open = true;
            app.start_op(cam::toolpath::OpKind::Profile);
            app.tp_list.edit_passes = true;
            if let RightMode::Op { op, .. } = &mut app.right {
                op.tool.per_second = true;
            }
        }
        "ramp" | "leads" | "order" | "startat" | "corners" | "passes" | "selector" | "through" => {
            app.new_file();
            app.confirm_job();
            circle(app);
            app.right_open = true;
            app.show_advanced = true;
            app.start_op(cam::toolpath::OpKind::Profile);
            if let RightMode::Op { tab, op, .. } = &mut app.right {
                *tab = match state {
                    "leads" => 1,
                    "order" => 2,
                    "startat" => 3,
                    "corners" => 4,
                    _ => 0,
                };
                if state == "through" {
                    op.cut_depth = 10.0;
                }
                op.ramp = state == "ramp";
                op.lead = state == "leads";
                op.ramp_kind = cam::toolpath::RampKind::Smooth;
            }
            if let RightMode::Op { op, .. } = app.right.clone() {
                match state {
                    "passes" => {
                        let mut o = (*op).clone();
                        o.cut_depth = 1.0;
                        o.tool.pass_depth = 0.25;
                        app.right = RightMode::Op { op: Box::new(o.clone()), editing: None, tab: 0, error: None };
                        app.open_passes(&o);
                    }
                    "selector" => app.open_selector(&op),
                    "through" => app.confirm_depth_then_calculate(),
                    _ => {}
                }
            }
        }
        // The list of pieces beside a piece that's cut, and the form to save it alone.
        "pieces" | "savepiece" => {
            open_state(app, "piece");
            app.selected = app.doc.pieces()[0].shapes.iter().copied().skip(1).collect();
            app.start_op(cam::toolpath::OpKind::Drill);
            app.calculate_op();
            app.view3d = false;
            app.left_tab = app::LeftTab::Layers;
            app.right = if state == "savepiece" { app::RightMode::Save } else { app::RightMode::List };
            app.right_open = true;
            app.save_piece = (state == "savepiece").then(|| app.doc.pieces()[0].id);
            app.selected.clear();
        }
        "checks" => {
            app.load_sample();
            app.view3d = false;
            app.doc.toolpaths[2].op.tool.flute_length = 0.05;
            app.doc.toolpaths[2].op.tool.feed = 0.0;
            app.checks.open = true;
            app.checks.for_save = Some(None);
        }
        "joins" => {
            app.new_file();
            app.left = LeftForm::None;
            let r = app.doc.add_vector(vec![geom::Path::closed(vec![[2.0, 2.0], [8.0, 2.0], [8.0, 8.0], [2.0, 8.0]])], Prim::Free);
            app.selected = vec![r];
            app.right_open = true;
            app.start_op(cam::toolpath::OpKind::Pocket);
            if let RightMode::Op { op, .. } = &mut app.right {
                op.raster = true;
                op.cut_depth = 0.1;
                op.profile_pass = cam::toolpath::ProfilePass::None;
            }
            app.calculate_op();
            app.selected.clear();
            app.view3d = true;
            app.cam = model::view3d::Camera {
                yaw: 20f32.to_radians(),
                tilt: 50f32.to_radians(),
                zoom: 6.0,
                pan: egui::vec2(-900.0, 300.0),
                flat: false,
            };
        }
        "missinglayers" => {
            app.load_sample();
            app.view3d = false;
            let mut op = app.doc.toolpaths[0].op.clone();
            op.name = "Rough cut".into();
            op.selector = None;
            op.paths.clear();
            op.source.clear();
            app.tp_tools.template_waiting = Some(toolpaths::templates::Waiting {
                items: vec![toolpaths::templates::Item { op, layer: Some("Outlines".into()), selector_layers: Vec::new() }],
                missing: vec!["Outlines".into()],
            });
        }
        "tpgroups" => {
            app.load_sample();
            app.view3d = false;
            app.persona = app::Persona::Machining;
            app.right_open = true;
            app.right = RightMode::List;
            // Two copies of the first toolpath, the others hidden: a group holds one tool's toolpaths.
            let first = app.doc.toolpaths[0].clone();
            for (k, t) in app.doc.toolpaths.iter_mut().enumerate() {
                t.visible = k == 0;
            }
            let mut copy = first;
            copy.op.name = format!("{} (2)", copy.op.name);
            app.doc.toolpaths.insert(1, copy);
            app.group_visible_toolpaths();
            if let Some(g) = app.doc.toolpaths.iter().find_map(|t| t.group.clone()) {
                app.set_group_optimized(&g, true);
            }
            app.time_open = std::env::var_os("BURIN_TIME").is_some();
        }
        "toolpatharray" => {
            app.load_sample();
            app.view3d = false;
            app.open_array_form();
        }
        // 3D finishing with a larger ball nose first: its form lists the tools.
        "finishchain" => {
            app.load_sample();
            app.view3d = false;
            app.set_persona(app::Persona::Machining);
            app.start_op(cam::toolpath::OpKind::Finish3D);
            let big = app.doc.tools.iter().find(|t| t.kind == model3d::relief::ToolKind::BallNose).cloned();
            if let (RightMode::Op { op, .. }, Some(mut big)) = (&mut app.right, big) {
                big.dia = op.tool.dia * 4.0;
                big.name = format!("Ball Nose ({} inch)", cam::toolpath::trim(big.dia));
                let mut mid = big.clone();
                mid.dia = op.tool.dia * 2.0;
                mid.name = format!("Ball Nose ({} inch)", cam::toolpath::trim(mid.dia));
                op.clearance_tool = Some(big);
                op.more_clearance = vec![mid];
            }
        }
        // The V-carve inlay's window, the sample's circle selected.
        "inlay" => {
            app.load_sample();
            app.view3d = false;
            app.selected = app.doc.vectors.iter().filter(|v| matches!(v.prim, Prim::Circle { .. })).map(|v| v.id).take(1).collect();
            app.open_inlay();
        }
        "merge" => {
            app.load_sample();
            app.view3d = false;
            app.open_merge_form();
        }
        "grouped" => {
            app.load_sample();
            app.selected = app.doc.vectors.iter().take(2).map(|v| v.id).collect();
            app.group_selected();
            app.view3d = false;
            app.right = RightMode::List;
        }
        _ => return false,
    }
    true
}

/// Job setup: material, zero, faces, no-go areas. Returns whether `state` is one of them.
fn job_scenes(app: &mut App, state: &str) -> bool {
    match state {
        "origin" | "origin_set" => {
            app.new_file();
            app.confirm_job();
            let circle = app.doc.add_vector(vec![geom::Path::closed(geom::circle([5.0, 5.0], 2.0))], Prim::Free);
            app.selected = vec![circle];
            app.doc.job.datum = Datum::Centre;
            if state == "origin_set" {
                app.open_job_setup();
            }
        }
        "millimetres" => {
            app.new_file();
            app.confirm_job();
            let (c, r) = ([300.0, 200.0], 80.0);
            let id = app.doc.add_vector(vec![geom::Path::closed(geom::circle(c, r))], Prim::Circle { c, r });
            app.selected = vec![id];
            app.right_open = true;
            app.start_op(cam::toolpath::OpKind::Profile);
            app.calculate_op();
            app.selected = vec![id];
            app.start_op(cam::toolpath::OpKind::Pocket);
            app.calculate_op();
            app.view3d = false;
            app.start_xform(app::Xform::Move);
            app.right = RightMode::List;
        }
        "board" => {
            app.metric_by_default = true;
            app.new_file();
            app.doc.job.thickness = 13.0;
            app.doc.job.spoil_board = 3.0;
        }
        "boardmaterial" | "boardalert" => {
            app.metric_by_default = true;
            app.new_file();
            app.confirm_job();
            app.doc.job.thickness = 13.0;
            app.doc.job.spoil_board = 3.0;
            let id = app.doc.add_vector(vec![geom::Path::closed(geom::circle([300.0, 200.0], 80.0))], Prim::Free);
            app.selected = vec![id];
            app.right_open = true;
            app.start_op(cam::toolpath::OpKind::Profile);
            if let RightMode::Op { op, .. } = &mut app.right {
                op.cut_depth = 16.5;
                op.tool.pass_depth = 100.0;
            }
            app.calculate_op();
            app.view3d = false;
            if state == "boardmaterial" {
                app.right = RightMode::Material(Box::new(app.doc.clone()));
            } else {
                app.right = RightMode::List;
                app.recalculate_all();
            }
        }
        "zero" => {
            app.metric_by_default = true;
            app.new_file();
            app.confirm_job();
            let id = app.doc.add_vector(vec![geom::Path::closed(geom::circle([300.0, 200.0], 80.0))], Prim::Free);
            app.selected = vec![id];
            app.doc.job.set_origin([317.0, 228.0]);
            app.view2d.grid = true;
            app.start_xform(app::Xform::Move);
        }
        "material-changed" => {
            app.load_sample();
            app.view3d = false;
            app.right = RightMode::List;
            app.stale.ask = true;
        }
        "plates" => {
            app.new_file();
            app.doc.job.units = app::Units::Mm;
            (app.doc.job.width, app.doc.job.height, app.doc.job.thickness) = (400.0, 400.0, 3.0);
            let frame = app.doc.add_vector(vec![geom::Path::closed(geom::rect([60.0, 50.0], 114.0, 98.0, 0.0))], app::Prim::Free);
            let prim = app::Prim::Text { at: [20.0, 40.0], height: 20.0, text: "Name".into(), style: Default::default() };
            let text = app.doc.add_vector(prim.paths(), prim);
            app.selected = vec![frame, text];
            app.open_plates();
            if let Some(f) = &mut app.plates {
                f.data = "Name;Room\nAnna;12\nBob;7\n".into();
                f.separator = drawing::plates::Separator::Semicolon;
                f.titles = true;
            }
        }
        "allsides" | "multisided" => {
            app.new_file();
            app.left = LeftForm::None;
            app.doc.job.two_sided = true;
            app.right_open = true;
            // The same circle from each side, each cut a little past half way: it comes out whole.
            for (face, y) in [(0u8, 6.0), (1u8, 4.0)] {
                app.doc.active_face = face;
                let c = app.doc.add_vector(vec![geom::Path::closed(geom::circle([4.5, y], 2.0))], Prim::Free);
                app.selected = vec![c];
                app.start_op(cam::toolpath::OpKind::Profile);
                if let RightMode::Op { op, .. } = &mut app.right {
                    op.cut_depth = app.doc.job.thickness * 0.55;
                }
                app.calculate_op();
            }
            app.doc.active_face = 0;
            app.selected.clear();
            app.right = RightMode::Preview;
            app.preview_all_sides();
            app.message = None;
            app.finish_preview();
            app.cam =
                model::view3d::Camera { yaw: 25f32.to_radians(), tilt: 40f32.to_radians(), zoom: 1.3, pan: egui::Vec2::ZERO, flat: false };
            if state == "multisided" {
                app.reset_preview();
                app.view3d = true;
                app.cam = model::view3d::Camera {
                    yaw: 25f32.to_radians(),
                    tilt: 75f32.to_radians(),
                    zoom: 1.3,
                    pan: egui::Vec2::ZERO,
                    flat: false,
                };
            }
        }
        "bottomside" => {
            app.new_file();
            app.left = LeftForm::None;
            circle(app);
            app.doc.job.two_sided = true;
            app.doc.active_face = 1;
            app.doc.add_vector(vec![geom::Path::closed(vec![[5.5, 2.0], [8.5, 2.0], [8.5, 4.5], [5.5, 4.5]])], Prim::Free);
            app.selected.clear();
        }
        // Two clamps on the sample, drawn in red, with their window open.
        "nogo" => {
            app.load_sample();
            app.view3d = false;
            let (w, h) = (app.doc.job.width, app.doc.job.height);
            app.doc.no_go = vec![
                geom::Path::closed(geom::rect([w * 0.5, -h * 0.04], w * 0.12, h * 0.1, 0.0)),
                geom::Path::closed(geom::rect([w * 1.04, h * 0.5], w * 0.1, h * 0.12, 0.0)),
            ];
            app.no_go_open = true;
        }
        _ => return false,
    }
    true
}

/// Sheets, pieces and nesting. Returns whether `state` is one of them.
fn sheet_scenes(app: &mut App, state: &str) -> bool {
    match state {
        "nestshape" => {
            app.new_file();
            // Triangles, L shapes and rings nested by their true shape, turning and mirroring.
            let mut ids = Vec::new();
            for k in 0..6 {
                let (x, y) = (0.3 + k as f64 * 1.6, 9.5);
                ids.push(app.doc.add_vector(vec![geom::Path::closed(vec![[x, y - 3.0], [x + 3.0, y - 3.0], [x, y]])], Prim::Free));
            }
            for k in 0..4 {
                let (x, y) = (0.3 + k as f64 * 2.4, 5.5);
                ids.push(app.doc.add_vector(
                    vec![geom::Path::closed(vec![
                        [x, y - 2.5],
                        [x + 2.0, y - 2.5],
                        [x + 2.0, y - 1.7],
                        [x + 0.8, y - 1.7],
                        [x + 0.8, y],
                        [x, y],
                    ])],
                    Prim::Free,
                ));
            }
            for k in 0..3 {
                let c = [1.5 + k as f64 * 3.0, 1.2];
                ids.push(
                    app.doc
                        .add_vector(vec![geom::Path::closed(geom::circle(c, 1.0)), geom::Path::closed(geom::circle(c, 0.6))], Prim::Free),
                );
            }
            app.selected = ids;
            app.start_xform(app::Xform::Nest);
            if let LeftForm::Xform(f) = &mut app.left {
                f.by_shape = true;
                f.nest_turn = true;
                f.nest_mirror = true;
            }
            app.apply_xform();
        }
        "nestfill" => {
            app.new_file();
            app.left = LeftForm::None;
            let frame = vec![geom::Path::closed(geom::rect([3.0, 6.5], 4.5, 4.5, 0.3)), geom::Path::closed(geom::circle([3.0, 6.5], 1.4))];
            let mut ids = vec![app.doc.add_vector(frame, Prim::Free)];
            ids.push(app.doc.add_vector(vec![geom::Path::closed(geom::circle([8.0, 2.0], 0.6))], Prim::Free));
            app.doc.nest_fill.insert(ids[1]);
            app.selected = ids;
            app.start_xform(app::Xform::Nest);
        }
        "nestoutline" => {
            app.new_file();
            // Parts nested inside a round outline chosen last.
            let mut ids: Vec<u64> = (0..14)
                .map(|k| {
                    app.doc.add_vector(
                        vec![geom::Path::closed(geom::rect(
                            [0.8 + (k % 7) as f64 * 1.3, 9.0 - (k / 7) as f64 * 0.6],
                            1.0,
                            0.5 + 0.1 * (k % 3) as f64,
                            0.0,
                        ))],
                        Prim::Free,
                    )
                })
                .collect();
            ids.push(app.doc.add_vector(vec![geom::Path::closed(geom::circle([5.0, 4.0], 3.6))], Prim::Free));
            app.selected = ids;
            app.start_xform(app::Xform::Nest);
            if let LeftForm::Xform(f) = &mut app.left {
                f.into_boundary = true;
            }
            app.apply_xform();
        }
        "partinpart" => {
            app.new_file();
            // Two frames and a handful of small squares: the squares go in the frames' holes.
            let mut ids = Vec::new();
            for k in 0..2 {
                let c = [3.0 + k as f64 * 4.0, 7.0];
                ids.push(app.doc.add_vector(
                    vec![geom::Path::closed(geom::rect(c, 4.0, 4.0, 0.0)), geom::Path::closed(geom::rect(c, 3.0, 3.0, 0.0))],
                    Prim::Free,
                ));
            }
            for k in 0..9 {
                ids.push(app.doc.add_vector(vec![geom::Path::closed(geom::circle([1.0 + k as f64 * 1.0, 2.0], 0.45))], Prim::Free));
            }
            app.selected = ids;
            app.start_xform(app::Xform::Nest);
            if let LeftForm::Xform(f) = &mut app.left {
                f.part_in_part = true;
            }
            app.apply_xform();
        }
        "nestturn" => {
            app.new_file();
            app.doc.job.height = 5.0;
            // Parts taller than the sheet, turned to lie along the rows.
            let ids: Vec<u64> = (0..3)
                .map(|k| app.doc.add_vector(vec![geom::Path::closed(geom::rect([2.0 + k as f64 * 1.5, 2.5], 1.0, 6.0, 0.0))], Prim::Free))
                .collect();
            app.selected = ids;
            app.start_xform(app::Xform::Nest);
            if let LeftForm::Xform(f) = &mut app.left {
                f.nest_turn = true;
            }
            app.apply_xform();
        }
        "nestsheets" => {
            app.new_file();
            app.left = LeftForm::None;
            // Twelve 3 inch squares nested on a 10 inch sheet: the ones that don't fit go on sheet 2.
            let mut ids = Vec::new();
            for k in 0..12 {
                let c = [1.0 + (k % 4) as f64 * 0.5, 1.0 + (k / 4) as f64 * 0.5];
                ids.push(app.doc.add_vector(vec![geom::Path::closed(geom::rect(c, 3.0, 3.0, 0.0))], Prim::Free));
            }
            app.selected = ids;
            app.start_xform(app::Xform::Nest);
            app.apply_xform();
            app.left = LeftForm::None;
            app.show_sheet(1);
            app.left_tab = app::LeftTab::Layers;
        }
        "sheets" => {
            app.new_file();
            app.left = LeftForm::None;
            // Two sheets: a circle on the first, a row of squares on the second, which shows.
            let unit = if app.doc.job.units == app::Units::Mm { 25.4 } else { 1.0 };
            let (c, r) = ([8.0 * unit, 6.0 * unit], 3.0 * unit);
            app.doc.add_vector(vec![geom::Path::closed(geom::circle(c, r))], Prim::Circle { c, r });
            app.add_sheet();
            // The second sheet is a narrower board of its own, its zero in its middle.
            let k = if app.doc.job.units == app::Units::Mm { 25.4 } else { 1.0 };
            app.doc.job.width = 12.0 * k;
            app.doc.job.height = 9.0 * k;
            app.doc.job.thickness = 0.25 * k;
            app.doc.job.datum = app::Datum::Centre;
            for i in 0..3 {
                app.doc.add_vector(
                    vec![geom::Path::closed(geom::rect([(2.5 + 3.5 * i as f64) * k, 4.5 * k], 2.0 * k, 2.0 * k, 0.0))],
                    Prim::Free,
                );
            }
            app.selected.clear();
            app.left_tab = app::LeftTab::Layers;
        }
        // A piece with one of its shapes selected, on a layer with a long name.
        "piece" => {
            app.new_file();
            app.left = LeftForm::None;
            app.screen = app::Screen::Work;
            app.doc.layers[0].name = "vue_du_solide_percages_et_decoupe".into();
            let plate = app.doc.add_vector(
                vec![geom::Path::closed(geom::rect([3.2, 6.0], 4.0, 3.0, 0.2))],
                Prim::Rect { c: [3.2, 6.0], w: 4.0, h: 3.0, corner: 0.2 },
            );
            let mut holes = Vec::new();
            for c in [[2.0, 5.2], [4.4, 5.2], [2.0, 6.8], [4.4, 6.8]] {
                holes.push(app.doc.add_vector(vec![geom::Path::closed(geom::circle(c, 0.2))], Prim::Circle { c, r: 0.2 }));
            }
            let c = [7.5, 3.0];
            app.doc.add_vector(vec![geom::Path::closed(geom::circle(c, 1.0))], Prim::Circle { c, r: 1.0 });
            app.selected = holes.iter().copied().chain([plate]).collect();
            app.make_piece();
            app.selected = vec![holes[1]];
        }
        _ => return false,
    }
    true
}

/// Tools, machines, post processors, templates and the command palette. Returns whether `state` is one of them.
fn machine_scenes(app: &mut App, state: &str) -> bool {
    match state {
        "tools" => {
            app.new_file();
            app.left = LeftForm::None;
            app.right_open = true;
            app.start_op(cam::toolpath::OpKind::Profile);
            app.open_tool_list(Some(0));
            // A link in the first tool's notes, shown under them.
            if let Some(tools) = app.tool_list.edit.as_mut() {
                if let Some(t) = tools.get_mut(app.tool_list.index) {
                    t.notes = "Bought at https://example.com/end-mills".into();
                }
            }
        }
        // The models to start from.
        "plaque" => app.load_starter(starters::Starter::Plaque),
        "coaster" => app.load_starter(starters::Starter::Coaster),
        "box" => app.load_starter(starters::Starter::BoxPanels),
        // The command search open, a word typed.
        "palette" => {
            app.new_file();
            app.left = LeftForm::None;
            circle(app);
            app.palette.open = true;
            app.palette.query = "po".into();
        }
        "toolgroups" => {
            app.new_file();
            app.left = LeftForm::None;
            app.right_open = true;
            app.start_op(cam::toolpath::OpKind::Profile);
            app.open_tool_list(Some(0));
            app.tool_list.groups_edit = vec!["Roughing/Big".into(), "Finishing".into()];
            if let Some(tools) = app.tool_list.edit.as_mut() {
                tools[2].group = "Roughing/Big".into();
                tools[1].group = "Roughing".into();
            }
            app.tool_list.group_picked = Some("Roughing/Big".into());
        }
        "modeling" | "clipart" | "layers" | "material" | "pocket" | "vcarve" | "rough" | "finish" | "drill" | "engrave" | "save"
        | "machining" => {
            app.new_file();
            app.left = LeftForm::None;
            circle(app);
            app.right_open = true;
            match state {
                "modeling" => app.left_tab = app::LeftTab::Modeling,
                "clipart" => app.left_tab = app::LeftTab::Clipart,
                "layers" => app.left_tab = app::LeftTab::Layers,
                "material" => app.right = RightMode::Material(Box::new(app.doc.clone())),
                "pocket" => app.start_op(cam::toolpath::OpKind::Pocket),
                "vcarve" => app.start_op(cam::toolpath::OpKind::VCarve),
                "rough" => app.start_op(cam::toolpath::OpKind::Rough3D),
                "finish" => app.start_op(cam::toolpath::OpKind::Finish3D),
                "drill" => app.start_op(cam::toolpath::OpKind::Drill),
                "engrave" => app.start_op(cam::toolpath::OpKind::Engrave),
                // The Machining workspace with its list of operations.
                "machining" => app.set_persona(app::Persona::Machining),
                _ => app.right = RightMode::Save,
            }
        }
        "posts" => {
            const DEMO: &str = "POST_NAME = \"Router G-code (mm) (*.tap)\"\nFILE_EXTENSION = \"tap\"\nUNITS = \"MM\"\nSUBSTITUTE = \"([91])[93]\"\nVAR X_POSITION = [X|C| X|1.3]\nbegin HEADER\n\"G21 [UNKNOWN_FIELD]\"\nbegin RAPID_MOVE\n\"G0[X]\"\nbegin FEED_MOVE\n\"G1[X]\"\n";
            app.new_file();
            app.left = LeftForm::None;
            circle(app);
            app.start_op(cam::toolpath::OpKind::Profile);
            app.calculate_op();
            app.view3d = false;
            app.right_open = true;
            app.right = RightMode::Save;
            app.posts.loaded.push(cam::postp::PostDef::parse(DEMO, &|_| None).unwrap());
            app.posts.index = cam::toolpath::POSTS.len();
        }
        // The CNC machines tab: two machines, the first in use, its form open.
        "machines" | "savemachine" | "machinesetup" | "machinesetup2" => {
            app.load_sample();
            app.view3d = false;
            app.set_persona(app::Persona::Machining);
            app.right_open = true;
            app.right = RightMode::Machines;
            let mut m = toolpaths::machines::MachineProfile::new("Atelier 600", &app.post_name(1));
            m.travel = [600.0, 400.0, 90.0];
            m.notes = "Broche 2,2 kW".into();
            let mut small = toolpaths::machines::MachineProfile::new("3018", &app.post_name(0));
            (small.travel, small.rapid, small.max_feed, small.accel, small.spindle) =
                ([300.0, 180.0, 45.0], 1500.0, 1000.0, 200.0, [0.0, 10000.0]);
            app.machines.list = vec![m, small];
            // Set here rather than with use_machine, which would keep them on this computer.
            (app.machines.chosen, app.machines.edit, app.posts.index) = (Some(0), Some(0), 1);
            if state.starts_with("machinesetup") {
                app.open_machine_setup();
                if state == "machinesetup2" {
                    let model = cam::machinelist::MODELS.iter().find(|m| m.model == "Desktop router 6040");
                    let machine = model.map(toolpaths::machinesetup::profile_of);
                    app.machines.setup = Some(toolpaths::machinesetup::MachineSetup { machine, ..Default::default() });
                }
            }
            if state == "savemachine" {
                app.right = RightMode::Save;
            }
        }
        // The machine file form with a post processor that comes with Burin.
        "postlib" => {
            app.load_sample();
            app.view3d = false;
            app.set_persona(app::Persona::Machining);
            app.right_open = true;
            app.right = RightMode::Save;
            app.posts.index = (0..app.post_count()).find(|i| app.post_name(*i) == "LinuxCNC (*.ngc)").unwrap_or(0);
        }
        _ => return false,
    }
    true
}

/// Files, preferences, help and the other dialogs. Returns whether `state` is one of them.
fn dialog_scenes(app: &mut App, state: &str) -> bool {
    match state {
        "unsaved" => {
            app.load_sample();
            app.dirty = true;
            app.leave_for(app::Leave::New);
        }
        // The sample's shapes in a group, selected.
        "preferences" => {
            app.load_sample();
            app.view3d = false;
            app.prefs.open = true;
        }
        "backups" => {
            app.load_sample();
            app.view3d = false;
            let dir = std::env::temp_dir().join("burin-sample-backups");
            let _ = std::fs::remove_dir_all(&dir);
            let _ = std::fs::create_dir_all(&dir);
            let file = dir.join("exemple.burin");
            let now = crate::platform::SystemTime::now().duration_since(crate::platform::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            for (i, ago) in [180u64, 2400, 9000, 90000, 400000].iter().enumerate() {
                let text = serde_json::to_string(&app.doc).unwrap_or_default() + &" ".repeat(i);
                let _ = crate::platform::write(&file, text);
                let _ = files::backups::keep_before_saving(&file, b"", now - ago, files::backups::Settings::default());
            }
            app.path = Some(file);
            app.dirty = false;
            app.backups_open = true;
        }
        "feedback" => {
            app.load_sample();
            app.view3d = false;
            app.report.issues_page = Some("https://example.org/issues/new".into());
            let ctx = egui::Context::default();
            app.open_feedback(&ctx, None);
            app.report.want_picture = None;
            if let Some(form) = &mut app.report.form {
                form.title = "Le perçage saute un trou".into();
                form.text = "Sur un cercle de 6 mm, le troisième trou est oublié.".into();
            }
        }
        "crashes" => {
            app.load_sample();
            app.view3d = false;
            let dir = std::env::temp_dir().join("burin-sample-crashes");
            let _ = std::fs::remove_dir_all(&dir);
            let sample = crash::Report {
                format: "burin-crash/1".into(),
                kind: "panic".into(),
                message: "index out of bounds: the len is 3 but the index is 7".into(),
                location: "src/toolpath.rs:812:14".into(),
                thread: "main".into(),
                version: env!("CARGO_PKG_VERSION").into(),
                system: "linux, 8 threads".into(),
                job: "3 shapes, 2 toolpaths, 1200 moves".into(),
                recent_actions: vec!["Recalculate All".into(), "Save Toolpaths...".into()],
                backtrace: vec![
                    "burin::toolpath::generate (src/toolpath.rs:812:14)".into(),
                    "burin::app::App::frame (src/app.rs:40:9)".into(),
                ],
                signature: "0".into(),
                ..Default::default()
            };
            crash::save_in(&dir.join("crashes"), sample, 1794041400);
            app.data_dir = Some(dir);
            app.crashes.checked = true;
            app.crashes.open = true;
        }
        "lasttime" => {
            app.load_sample();
            app.view3d = false;
            app.dirty = false;
        }
        "support" => {
            app.load_sample();
            app.view3d = false;
            app.support_open = true;
        }
        "variables" => {
            app.load_sample();
            app.view3d = false;
            app.doc.variables =
                vec![formula::Variable { name: "thick".into(), value: 0.75 }, formula::Variable { name: "tab_len".into(), value: 0.5 }];
            app.open_variables();
        }
        "printsetup" => {
            app.load_sample();
            app.view3d = false;
            app.print_setup.paper = files::printing::Paper::A4;
            app.print_setup_open = true;
        }
        "help" => {
            app.load_sample();
            app.view3d = false;
            app.help_open = true;
            app.help_page = 4;
        }
        _ => return false,
    }
    true
}

/// A small made-up picture for checking the trace screen.
fn demo_picture() -> drawing::bitmap::Image {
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
    drawing::bitmap::Image { w, h, rgba: std::sync::Arc::new(rgba) }
}
