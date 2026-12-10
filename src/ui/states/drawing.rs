//! The screens of the 2D drawing: shapes drawn, edited, moved and measured.

use super::samples::{self, demo_picture};
use crate::ui::*;
use crate::{cam, fonts, formula, geom, model3d};
use app::{DrawForm, DrawKind, LeftForm, Prim, RightMode};
use drawing::constraints::Kind;
use drawing::types::{DimMode, Elem};

/// The shapes of the plate the similar-shapes, rules and 2D toolpath screens share, by number.
struct HoledPlate {
    holes: Vec<u64>,
    plate: u64,
    big: u64,
}

pub(super) fn job(app: &mut App) {
    app.new_file();
}

pub(super) fn drawing(app: &mut App) {
    app.new_file();
    app.left = LeftForm::None;
}

/// The measure tool: two points measured.
pub(super) fn measure(app: &mut App) {
    let (w, h) = measure_tool(app);
    app.measure.line = Some(([w * 0.2, h * 0.25], [w * 0.8, h * 0.75]));
    // The pointer near the rectangle's bottom left, where it catches.
    app.view2d.cursor = Some([w * 0.2 + w * 0.08 + 0.5, h * 0.25 + 0.5]);
    app.measure.cursor = app.view2d.cursor;
}

/// The measure tool: a rounded rectangle's arc clicked.
pub(super) fn inspect(app: &mut App) {
    let (w, h) = measure_tool(app);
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

/// A rounded rectangle on a new job, the measure tool in hand. Returns the job's width and height.
fn measure_tool(app: &mut App) -> (f64, f64) {
    app.new_file();
    app.left = LeftForm::None;
    let (w, h) = (app.doc.job.width, app.doc.job.height);
    app.doc.add_vector(vec![geom::Path::closed(geom::rect([w / 2.0, h / 2.0], w * 0.6, h * 0.5, w * 0.08))], app::Prim::Free);
    app.tool = app::Tool2::Measure;
    (w, h)
}

pub(super) fn circle(app: &mut App) {
    app.new_file();
    samples::circle(app);
    let mut f = DrawForm::new(DrawKind::Circle, &app.doc.job);
    f.c = [4.3034, 5.9983];
    f.r = 1.2;
    app.left = LeftForm::Draw(f);
    app.right_open = true;
    app.right = RightMode::List;
}

pub(super) fn picturehandles(app: &mut App) {
    app.new_file();
    app.place_bitmap("photo".into(), "photo".into(), demo_picture());
    app.doc.bitmaps[0].width = 5.0;
    app.doc.bitmaps[0].at = [2.5, 3.0];
    app.doc.bitmaps[0].angle = 20.0;
    app.doc.bitmaps[0].fade = 0.2;
    app.pictures.chosen = Some(0);
    app.left = LeftForm::None;
}

pub(super) fn spelling(app: &mut App) {
    app.new_file();
    app.start_draw(app::DrawKind::Text);
    if let LeftForm::Draw(f) = &mut app.left {
        f.text = "Attelier de mennuiserie".into();
    }
}

pub(super) fn turnedbox(app: &mut App) {
    app.new_file();
    app.left = LeftForm::None;
    let id = app.doc.add_vector(vec![geom::Path::closed(geom::rect([5.0, 5.0], 5.0, 2.5, 0.0))], Prim::Free);
    app.selected = vec![id];
    app.turn_selected(25.0);
    app.handles_on = Some(vec![id]);
    app.start_xform(app::Xform::Scale);
}

pub(super) fn gridspacing(app: &mut App) {
    app.new_file();
    app.left = LeftForm::None;
    samples::circle(app);
    app.view2d.grid = true;
    app.view2d.snap = true;
    app.view2d.grid_spacing = 0.5;
}

pub(super) fn railpairs(app: &mut App) {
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
    app.cam = model::view3d::Camera { yaw: 25f32.to_radians(), tilt: 45f32.to_radians(), zoom: 1.3, pan: egui::Vec2::ZERO, flat: false };
}

pub(super) fn railsweep(app: &mut App) {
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
    app.cam = model::view3d::Camera { yaw: 25f32.to_radians(), tilt: 45f32.to_radians(), zoom: 1.3, pan: egui::Vec2::ZERO, flat: false };
}

pub(super) fn kerning(app: &mut App) {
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

pub(super) fn upright(app: &mut App) {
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

pub(super) fn textfit(app: &mut App) {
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

pub(super) fn fonts(app: &mut App) {
    font_list(app, String::new());
}

pub(super) fn fonts_symbols(app: &mut App) {
    font_list(app, "Awesome".into());
}

/// Lines of text in several fonts, the text form open, and the font list open on the fonts whose name holds `filter`.
fn font_list(app: &mut App, filter: String) {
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
    app.open_font_list = Some(filter);
    f.text_style = fonts::TextStyle { font: system, bold: true, ..Default::default() };
    app.left = LeftForm::Draw(f);
}

pub(super) fn trim_before(app: &mut App) {
    plate_and_line_to_trim(app);
}

pub(super) fn trim_after(app: &mut App) {
    plate_and_line_to_trim(app);
    app.trim_at([6.5, 3.0], 0.1, false);
}

/// A dimensioned plate crossed by a line, the trim tool open.
fn plate_and_line_to_trim(app: &mut App) {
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
}

pub(super) fn tee_before(app: &mut App) {
    joined_tee(app);
    app.selected.clear();
    app.start_constraint_form();
}

pub(super) fn tee_after(app: &mut App) {
    let post = joined_tee(app);
    let i = app.doc.constraints.iter().position(|c| c.kind == Kind::Distance && c.items.iter().any(|e| e.vector_id() == post)).unwrap();
    app.set_dimension(i, 3.5);
    app.selected.clear();
    app.start_constraint_form();
}

/// Two dimensioned rectangles trimmed and joined into a T. Returns the upright one's number.
fn joined_tee(app: &mut App) -> u64 {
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
    post
}

pub(super) fn sweep(app: &mut App) {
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

pub(super) fn editcircle(app: &mut App) {
    app.new_file();
    app.confirm_job();
    let circle = Prim::Circle { c: [4.0, 6.0], r: 1.5 };
    let id = app.doc.add_vector(circle.paths(), circle);
    app.selected = vec![id];
    app.start_draw(DrawKind::Circle);
}

pub(super) fn editpolygon(app: &mut App) {
    app.new_file();
    app.confirm_job();
    let hexagon = Prim::Polygon { c: [6.0, 4.0], r: 2.0, sides: 6 };
    let id = app.doc.add_vector(hexagon.paths(), hexagon);
    app.selected = vec![id];
    app.edit_selected_shape();
}

pub(super) fn trace(app: &mut App) {
    picture_to_trace(app);
}

pub(super) fn traced(app: &mut App) {
    picture_to_trace(app);
    let mut f = drawing::bitmap::TraceForm { color: true, ..drawing::bitmap::TraceForm::new() };
    f.sorted = Some(drawing::bitmap::sort_colors(&demo_picture(), 4));
    f.ticked = vec![true, true, true, false];
    app.apply_trace(&f);
    app.selected.clear();
}

/// The sample picture placed, the trace form open on its colours.
fn picture_to_trace(app: &mut App) {
    app.new_file();
    app.left = LeftForm::None;
    app.place_bitmap("sample.png".into(), "sample".into(), demo_picture());
    app.start_trace();
    if let LeftForm::Trace(f) = &mut app.left {
        f.color = true;
    }
}

pub(super) fn distort(app: &mut App) {
    word_to_distort(app);
}

pub(super) fn distorted(app: &mut App) {
    let word = word_to_distort(app);
    app.apply_envelope(drawing::types::EnvelopeKind::BoundingBox);
    let c = app.envelope.as_ref().unwrap().corners;
    app.move_envelope_corner(2, [c[2][0] + 0.5, c[2][1] + 2.2]);
    app.move_envelope_corner(3, [c[3][0] - 0.5, c[3][1] + 0.6]);
    app.selected = vec![word];
}

/// A word selected, the distort form open. Returns the word's number.
fn word_to_distort(app: &mut App) -> u64 {
    app.new_file();
    app.left = LeftForm::None;
    let text = Prim::Text { at: [2.2, 4.0], height: 1.6, text: "Burin".into(), style: Default::default() };
    let word = app.doc.add_vector(text.paths(), text);
    app.selected = vec![word];
    app.start_xform(app::Xform::Distort);
    word
}

pub(super) fn grid(app: &mut App) {
    circle_on_grid(app);
    app.view3d = false;
}

pub(super) fn grid3d(app: &mut App) {
    circle_on_grid(app);
    app.view3d = true;
}

/// A circle on a new job, the grid showing.
fn circle_on_grid(app: &mut App) {
    app.new_file();
    app.left = LeftForm::None;
    samples::circle(app);
    app.selected.clear();
    app.view2d.grid = true;
}

pub(super) fn sketch(app: &mut App) {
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

pub(super) fn similar(app: &mut App) {
    let plate = holed_plate(app);
    app.selected = vec![plate.holes[0]];
    app.start_xform(app::Xform::Bulk);
    app.select_similar(0.01);
}

pub(super) fn rules(app: &mut App) {
    let HoledPlate { holes, plate, big } = holed_plate(app);
    let round = |v| Elem::Round { v };
    app.add_constraint(Kind::Equal, vec![round(holes[0]), round(holes[1])]);
    app.add_constraint(Kind::Equal, vec![round(holes[1]), round(holes[2])]);
    app.add_constraint(Kind::Diameter, vec![round(big)]);
    app.add_constraint(Kind::Coincident, vec![Elem::Node { v: plate, path: 0, node: 0 }, Elem::Centre { v: holes[0] }]);
    app.selected.clear();
    app.start_constraint_form();
}

pub(super) fn paths2d(app: &mut App) {
    let HoledPlate { plate, big, .. } = holed_plate(app);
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

/// A square plate with four small holes near its corners and a big one in the middle.
fn holed_plate(app: &mut App) -> HoledPlate {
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
    HoledPlate { holes, plate, big }
}

pub(super) fn move_screen(app: &mut App) {
    circle_and_list(app);
    app.start_xform(app::Xform::Move);
}

pub(super) fn align(app: &mut App) {
    circle_and_list(app);
    app.start_xform(app::Xform::Align);
}

pub(super) fn array(app: &mut App) {
    circle_and_list(app);
    app.start_xform(app::Xform::BlockCopy);
}

pub(super) fn lines(app: &mut App) {
    circle_and_list(app);
    app.left = LeftForm::Draw(DrawForm::new(DrawKind::Polyline, &app.doc.job));
}

pub(super) fn validate(app: &mut App) {
    circle_and_list(app);
    app.start_xform(app::Xform::Validate);
    app.validate();
}

pub(super) fn dimension(app: &mut App) {
    circle_and_list(app);
    app.start_xform(app::Xform::Dimension);
}

/// A selected circle on a new job, the right panel open, no form on the left.
fn circle_and_list(app: &mut App) {
    app.new_file();
    samples::circle(app);
    app.right_open = true;
    app.left = LeftForm::None;
}

/// A shape selected for moving beside one selected for resizing can't be shown at once: this is the second.
pub(super) fn handles(app: &mut App) {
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

pub(super) fn dimension_handles(app: &mut App) {
    app.new_file();
    app.left = LeftForm::None;
    app.screen = app::Screen::Work;
    app.doc.add_vector(
        vec![geom::Path::closed(geom::rect([4.0, 5.0], 4.0, 3.0, 0.0))],
        Prim::Rect { c: [4.0, 5.0], w: 4.0, h: 3.0, corner: 0.0 },
    );
    let mut f = app::XformForm::new(app::Xform::Dimension, &app.doc.job);
    (f.size, f.distance) = (0.35, 0.8);
    app.add_dimension([2.0, 6.5], [6.0, 6.5], drawing::types::DimKind::Length, &f);
}

/// A text on an arch, slid along it, its settings open.
pub(super) fn text_on_curve(app: &mut App) {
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

pub(super) fn rotate(app: &mut App) {
    app.load_sample();
    app.view3d = false;
    app.right = RightMode::List;
    let id = app.doc.vectors[0].id;
    app.selected = vec![id];
    app.handles_on = Some(vec![id]);
}

pub(super) fn pencil(app: &mut App) {
    app.new_file();
    app.place_bitmap("photo".into(), "photo".into(), demo_picture());
    app.left = app::LeftForm::None;
    app.tool = app::Tool2::Pencil;
    app.pencil.stroke =
        (0..=120).map(|i| [100.0 + i as f64 * 3.0, 200.0 + (i as f64 * 0.08).sin() * 60.0 + if i % 3 == 0 { 0.8 } else { 0.0 }]).collect();
}

pub(super) fn anchors(app: &mut App) {
    app.new_file();
    app.left = app::LeftForm::None;
    app.tool = app::Tool2::Pencil;
    app.pencil.stroke =
        (0..=120).map(|i| [100.0 + i as f64 * 3.0, 200.0 + (i as f64 * 0.08).sin() * 60.0 + if i % 3 == 0 { 0.8 } else { 0.0 }]).collect();
    // At the zoom the window will show, as when drawn by hand.
    app.view2d.scale = 0.92;
    app.finish_pencil(false);
    app.tool = app::Tool2::Nodes;
    if let Some(id) = app.selected.first().copied() {
        app.picked_nodes = vec![(id, 2)];
    }
}

/// The 3D shape form open on a selected circle.
pub(super) fn shapeform(app: &mut App) {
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

/// A smooth 3D shape that fades to one side, its handles in the 3D view.
pub(super) fn shape_handles(app: &mut App) {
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

pub(super) fn varshape(app: &mut App) {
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

pub(super) fn varcopy(app: &mut App) {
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

pub(super) fn anglearc(app: &mut App) {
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

pub(super) fn sketchcard(app: &mut App) {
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

pub(super) fn guideprops(app: &mut App) {
    app.new_file();
    app.left = LeftForm::None;
    let (w, h) = (app.doc.job.width, app.doc.job.height);
    app.doc.add_vector(vec![geom::Path::closed(geom::rect([w * 0.5, h * 0.5], w / 3.0, h / 3.0, 0.0))], Prim::Free);
    app.doc.guides.push(drawing::types::Guide::straight(false, h / 3.0));
    let mut g = drawing::types::Guide::straight(true, w / 3.0);
    g.pivot = h / 3.0;
    g.set_angle(60.0);
    app.doc.guides.push(g);
    app.guide_form = Some(1);
}
