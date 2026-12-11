//! The screens of the 2D drawing: shapes drawn, edited, moved and measured.

use super::samples::{self, demo_picture};
use crate::project::constraints::{DimMode, Kind};
use crate::project::{DrawForm, DrawKind, Elem, Prim};
use crate::ui::drawing::edit::{arranging, trimming};
use crate::ui::drawing::{bulk, xform_bulk};
use crate::ui::*;
use crate::{cam, geom, model3d};
use app::{LeftForm, RightMode};

mod codes;
mod sketch;
mod text;

pub(super) use codes::{code, code_bars, code_contact, code_copies, code_list, code_narrow, code_remarks, code_search, code_wrong};
pub(super) use sketch::{anglearc, dimension_handles, sketch, varcopy, varshape};
pub(super) use text::{
    distort, distorted, fonts, fonts_single_line, fonts_symbols, kerning, missing_fonts, single_line_sheet, spelling, text_on_curve,
    textfit, upright,
};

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
    app.drawing.in_hand.form = LeftForm::None;
}

/// The measure tool: two points measured.
pub(super) fn measure(app: &mut App) {
    let (w, h) = measure_tool(app);
    app.drawing.measure.line = Some(([w * 0.2, h * 0.25], [w * 0.8, h * 0.75]));
    // The pointer near the rectangle's bottom left, where it catches.
    app.drawing.view2d.cursor = Some([w * 0.2 + w * 0.08 + 0.5, h * 0.25 + 0.5]);
    app.drawing.measure.cursor = app.drawing.view2d.cursor;
}

/// The measure tool: a rounded rectangle's arc clicked.
pub(super) fn inspect(app: &mut App) {
    let (w, h) = measure_tool(app);
    app.drawing.measure.mode = drawing::measure::MeasureMode::Shape;
    let path = app.work.doc.vectors[0].paths[0].clone();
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
    app.drawing.measure.inspected = Some(drawing::measure::Inspected { vector: app.work.doc.vectors[0].id, path: 0, edge });
}

/// A rounded rectangle on a new job, the measure tool in hand. Returns the job's width and height.
fn measure_tool(app: &mut App) -> (f64, f64) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    let (w, h) = (app.work.doc.job.width, app.work.doc.job.height);
    app.work
        .doc
        .add_vector(vec![geom::Path::closed(geom::rect([w / 2.0, h / 2.0], w * 0.6, h * 0.5, w * 0.08))], crate::project::Prim::Free);
    app.drawing.in_hand.tool = app::Tool2::Measure;
    (w, h)
}

pub(super) fn circle(app: &mut App) {
    app.new_file();
    samples::circle(app);
    let mut f = DrawForm::new(DrawKind::Circle, &app.work.doc.job);
    f.c = [4.3034, 5.9983];
    f.r = 1.2;
    app.drawing.in_hand.form = LeftForm::Draw(f);
    app.machining.right_open = true;
    app.machining.right = RightMode::List;
}

pub(super) fn picturehandles(app: &mut App) {
    app.new_file();
    app.drawing.pictures.place_bitmap(&mut app.work, &mut app.layout, "photo".into(), "photo".into(), demo_picture());
    app.work.doc.bitmaps[0].width = 5.0;
    app.work.doc.bitmaps[0].at = [2.5, 3.0];
    app.work.doc.bitmaps[0].angle = 20.0;
    app.work.doc.bitmaps[0].fade = 0.2;
    app.drawing.pictures.chosen = Some(0);
    app.drawing.in_hand.form = LeftForm::None;
}

pub(super) fn turnedbox(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    let id = app.work.doc.add_vector(vec![geom::Path::closed(geom::rect([5.0, 5.0], 5.0, 2.5, 0.0))], Prim::Free);
    app.work.selection.shapes = vec![id];
    arranging::turn_selected(&mut app.work, 25.0);
    app.work.selection.handles_on = Some(vec![id]);
    app.drawing.in_hand.start_xform(&app.work, &mut app.layout, app::Xform::Scale);
}

pub(super) fn gridspacing(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    samples::circle(app);
    app.drawing.view2d.grid = true;
    app.drawing.view2d.snap = true;
    app.drawing.view2d.grid_spacing = 0.5;
}

pub(super) fn railpairs(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    // Two frames swept at once: two pairs of closed rails, one moulding.
    let rect = |c: [f64; 2], w: f64, h: f64| geom::Path::closed(geom::rect(c, w, h, 0.0));
    let o1 = app.work.doc.add_vector(vec![rect([3.0, 5.0], 4.0, 6.0)], Prim::Free);
    let i1 = app.work.doc.add_vector(vec![rect([3.0, 5.0], 2.6, 4.6)], Prim::Free);
    let o2 = app.work.doc.add_vector(vec![rect([7.5, 5.0], 4.0, 4.0)], Prim::Free);
    let i2 = app.work.doc.add_vector(vec![rect([7.5, 5.0], 2.6, 2.6)], Prim::Free);
    let moulding = app.work.doc.add_vector(
        vec![geom::Path::open(vec![[1.0, 9.6], [1.2, 9.75], [1.5, 9.8], [1.7, 9.95], [2.0, 9.98], [2.4, 9.9], [2.6, 9.6]])],
        Prim::Free,
    );
    app.work.selection.shapes = vec![o1, i1, moulding];
    app.model3d.model_tools.open_two_rail_sweep(&app.work);
    if let Some(mut f) = app.model3d.model_tools.sweep.clone() {
        f.rails.extend([o2, i2]);
        app.model3d.two_rail_sweep(&mut app.work, &f);
        app.model3d.model_tools.sweep = Some(f);
    }
    app.work.selection.shapes.clear();
    app.layout.left_tab = app::LeftTab::Modeling;
    app.layout.view3d = true;
    app.model3d.view.cam =
        model::view3d::Camera { yaw: 25f32.to_radians(), tilt: 45f32.to_radians(), zoom: 1.3, pan: egui::Vec2::ZERO, flat: false };
}

pub(super) fn railsweep(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    // A frame: two closed rails, a moulding's cross section, the middle filled.
    let outer = app.work.doc.add_vector(vec![geom::Path::closed(geom::rect([5.0, 5.0], 8.0, 6.0, 0.0))], Prim::Free);
    let inner = app.work.doc.add_vector(vec![geom::Path::closed(geom::rect([5.0, 5.0], 6.0, 4.0, 0.0))], Prim::Free);
    let moulding = app.work.doc.add_vector(
        vec![geom::Path::open(vec![[1.0, 8.6], [1.2, 8.75], [1.5, 8.8], [1.7, 9.05], [2.0, 9.1], [2.4, 8.95], [2.6, 8.6]])],
        Prim::Free,
    );
    app.work.selection.shapes = vec![outer, inner, moulding];
    app.model3d.model_tools.open_two_rail_sweep(&app.work);
    if let Some(mut f) = app.model3d.model_tools.sweep.clone() {
        f.fill_centre = true;
        app.model3d.two_rail_sweep(&mut app.work, &f);
        app.model3d.model_tools.sweep = Some(f);
    }
    app.layout.left_tab = app::LeftTab::Modeling;
    app.layout.view3d = true;
    app.model3d.view.cam =
        model::view3d::Camera { yaw: 25f32.to_radians(), tilt: 45f32.to_radians(), zoom: 1.3, pan: egui::Vec2::ZERO, flat: false };
}

pub(super) fn trim_before(app: &mut App) {
    plate_and_line_to_trim(app);
}

pub(super) fn trim_after(app: &mut App) {
    plate_and_line_to_trim(app);
    trimming::trim_at(&mut app.work, &mut app.drawing.rules, [6.5, 3.0], 0.1, false);
}

/// A dimensioned plate crossed by a line, the trim tool open.
fn plate_and_line_to_trim(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    let plate = app.work.doc.add_vector(
        vec![geom::Path::closed(geom::rect([5.0, 5.0], 6.0, 4.0, 0.0))],
        Prim::Rect { c: [5.0, 5.0], w: 6.0, h: 4.0, corner: 0.0 },
    );
    app.work.doc.add_vector(vec![geom::Path::open(vec![[5.0, 1.5], [5.0, 8.5]])], Prim::Free);
    app.drawing.rules.add_constraint(&mut app.work, Kind::Fixed, vec![Elem::Node { v: plate, path: 0, node: 0 }]);
    app.drawing.rules.make_dimension(&mut app.work, &[Elem::Seg { v: plate, path: 0, seg: 0 }], DimMode::Smart);
    app.drawing.rules.make_dimension(&mut app.work, &[Elem::Seg { v: plate, path: 0, seg: 1 }], DimMode::Smart);
    app.drawing.rules.dim.edit = None;
    app.work.selection.shapes.clear();
    app.drawing.in_hand.start_xform(&app.work, &mut app.layout, app::Xform::Trim);
}

pub(super) fn tee_before(app: &mut App) {
    joined_tee(app);
    app.work.selection.shapes.clear();
    app.drawing.start_constraint_form(&app.work, &mut app.layout);
}

pub(super) fn tee_after(app: &mut App) {
    let post = joined_tee(app);
    let i = app.work.doc.constraints.iter().position(|c| c.kind == Kind::Distance && c.items.iter().any(|e| e.vector() == post)).unwrap();
    app.drawing.rules.set_dimension(&mut app.work, &app.drawing.view2d, i, 3.5);
    app.work.selection.shapes.clear();
    app.drawing.start_constraint_form(&app.work, &mut app.layout);
}

/// Two dimensioned rectangles trimmed and joined into a T. Returns the upright one's number.
fn joined_tee(app: &mut App) -> u64 {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    let mut rect_at = |c: [f64; 2], w: f64, h: f64| {
        app.work.doc.add_vector(vec![geom::Path::closed(geom::rect(c, w, h, 0.0))], Prim::Rect { c, w, h, corner: 0.0 })
    };
    let base = rect_at([5.0, 3.0], 6.0, 2.0);
    let post = rect_at([5.0, 5.5], 2.0, 5.0);
    app.drawing.rules.add_constraint(&mut app.work, Kind::Fixed, vec![Elem::Node { v: base, path: 0, node: 0 }]);
    app.drawing.rules.make_dimension(&mut app.work, &[Elem::Seg { v: base, path: 0, seg: 0 }], DimMode::Smart);
    app.drawing.rules.make_dimension(&mut app.work, &[Elem::Seg { v: base, path: 0, seg: 1 }], DimMode::Smart);
    app.drawing.rules.make_dimension(&mut app.work, &[Elem::Seg { v: post, path: 0, seg: 2 }], DimMode::Smart);
    app.drawing.rules.dim.edit = None;
    trimming::trim_at(&mut app.work, &mut app.drawing.rules, [5.0, 4.0], 0.05, false);
    trimming::trim_at(&mut app.work, &mut app.drawing.rules, [5.0, 3.0], 0.05, false);
    xform_bulk::rejoin_all(&mut app.work, &mut app.drawing.rules, 0.01);
    app.drawing.rules.maintain_constraints(&mut app.work, &app.drawing.view2d);
    app.drawing.distort.drop_stale_envelope(&app.drawing.in_hand.form);
    post
}

pub(super) fn sweep(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    for y in [3.0, 4.5, 6.0, 7.5] {
        app.work.doc.add_vector(vec![geom::Path::open(vec![[1.0, y], [9.0, y]])], Prim::Free);
    }
    app.work.doc.add_vector(vec![geom::Path::open(vec![[5.0, 1.0], [5.0, 9.0]])], Prim::Free);
    app.work.selection.shapes.clear();
    app.drawing.in_hand.start_xform(&app.work, &mut app.layout, app::Xform::Trim);
    for y in [3.0, 4.5, 6.0] {
        trimming::trim_at(&mut app.work, &mut app.drawing.rules, [7.0, y], 0.05, false);
    }
}

pub(super) fn editcircle(app: &mut App) {
    app.new_file();
    app.confirm_job();
    let circle = Prim::Circle { c: [4.0, 6.0], r: 1.5 };
    let id = app.work.doc.add_vector(circle.paths(), circle);
    app.work.selection.shapes = vec![id];
    app.start_draw(DrawKind::Circle);
}

pub(super) fn editpolygon(app: &mut App) {
    app.new_file();
    app.confirm_job();
    let hexagon = Prim::Polygon { c: [6.0, 4.0], r: 2.0, sides: 6 };
    let id = app.work.doc.add_vector(hexagon.paths(), hexagon);
    app.work.selection.shapes = vec![id];
    app.edit_selected_shape();
}

pub(super) fn edit_turned_text(app: &mut App) {
    app.new_file();
    app.confirm_job();
    let text = Prim::Text { at: [2.0, 3.0], height: 1.5, text: "Burin".into(), style: Default::default() };
    let id = app.work.doc.add_vector(text.paths(), text);
    app.work.selection.shapes = vec![id];
    app.work.map_selected(|p| [p[0] * 1.3, p[1]]);
    arranging::turn_selected(&mut app.work, 30.0);
    app.edit_selected_shape();
}

pub(super) fn trace(app: &mut App) {
    picture_to_trace(app);
}

pub(super) fn traced(app: &mut App) {
    picture_to_trace(app);
    let mut f = drawing::bitmap::TraceForm { color: true, ..drawing::bitmap::TraceForm::new() };
    f.sorted = Some(crate::project::pictures::sort_colors(&demo_picture(), 4));
    f.ticked = vec![true, true, true, false];
    app.drawing.pictures.apply_trace(&mut app.work, &f);
    app.work.selection.shapes.clear();
}

/// The sample picture placed, the trace form open on its colours.
fn picture_to_trace(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    app.drawing.pictures.place_bitmap(&mut app.work, &mut app.layout, "sample.png".into(), "sample".into(), demo_picture());
    app.drawing.in_hand.start_trace(&mut app.layout);
    if let LeftForm::Trace(f) = &mut app.drawing.in_hand.form {
        f.color = true;
    }
}

pub(super) fn grid(app: &mut App) {
    circle_on_grid(app);
    app.layout.view3d = false;
}

pub(super) fn grid3d(app: &mut App) {
    circle_on_grid(app);
    app.layout.view3d = true;
}

/// A circle on a new job, the grid showing.
fn circle_on_grid(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    samples::circle(app);
    app.work.selection.shapes.clear();
    app.drawing.view2d.grid = true;
}

pub(super) fn similar(app: &mut App) {
    let plate = holed_plate(app);
    app.work.selection.shapes = vec![plate.holes[0]];
    app.drawing.in_hand.start_xform(&app.work, &mut app.layout, app::Xform::Bulk);
    bulk::select_similar(&mut app.work, 0.01);
}

pub(super) fn rules(app: &mut App) {
    let HoledPlate { holes, plate, big } = holed_plate(app);
    let round = |v| Elem::Round { v };
    app.drawing.rules.add_constraint(&mut app.work, Kind::Equal, vec![round(holes[0]), round(holes[1])]);
    app.drawing.rules.add_constraint(&mut app.work, Kind::Equal, vec![round(holes[1]), round(holes[2])]);
    app.drawing.rules.add_constraint(&mut app.work, Kind::Diameter, vec![round(big)]);
    app.drawing.rules.add_constraint(
        &mut app.work,
        Kind::Coincident,
        vec![Elem::Node { v: plate, path: 0, node: 0 }, Elem::Centre { v: holes[0] }],
    );
    app.work.selection.shapes.clear();
    app.drawing.start_constraint_form(&app.work, &mut app.layout);
}

pub(super) fn paths2d(app: &mut App) {
    let HoledPlate { plate, big, .. } = holed_plate(app);
    app.work.selection.shapes = vec![big];
    app.machining.start_op(&mut app.work, &mut app.drawing.pictures, cam::toolpath::OpKind::Pocket);
    app.calculate_op();
    app.layout.view3d = false;
    app.machining.right = RightMode::List;
    app.work.selection.shapes = vec![plate];
    app.machining.start_op(&mut app.work, &mut app.drawing.pictures, cam::toolpath::OpKind::Profile);
    app.calculate_op();
    app.layout.view3d = false;
    app.machining.right = RightMode::List;
}

/// A square plate with four small holes near its corners and a big one in the middle.
fn holed_plate(app: &mut App) -> HoledPlate {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    app.machining.right_open = true;
    let mut holes = Vec::new();
    for (i, c) in [[2.0, 2.0], [8.0, 2.0], [2.0, 8.0], [8.0, 8.0]].into_iter().enumerate() {
        let r = if i < 4 { 0.08 } else { 0.2 };
        holes.push(app.work.doc.add_vector(vec![geom::Path::closed(geom::circle(c, r))], Prim::Circle { c, r }));
    }
    let plate = app.work.doc.add_vector(
        vec![geom::Path::closed(geom::rect([5.0, 5.0], 8.0, 8.0, 0.0))],
        Prim::Rect { c: [5.0, 5.0], w: 8.0, h: 8.0, corner: 0.0 },
    );
    let (c, r) = ([5.0, 5.0], 1.5);
    let big = app.work.doc.add_vector(vec![geom::Path::closed(geom::circle(c, r))], Prim::Circle { c, r });
    HoledPlate { holes, plate, big }
}

pub(super) fn move_screen(app: &mut App) {
    circle_and_list(app);
    app.drawing.in_hand.start_xform(&app.work, &mut app.layout, app::Xform::Move);
}

pub(super) fn align(app: &mut App) {
    circle_and_list(app);
    app.drawing.in_hand.start_xform(&app.work, &mut app.layout, app::Xform::Align);
}

pub(super) fn array(app: &mut App) {
    circle_and_list(app);
    app.drawing.in_hand.start_xform(&app.work, &mut app.layout, app::Xform::BlockCopy);
}

pub(super) fn lines(app: &mut App) {
    circle_and_list(app);
    app.drawing.in_hand.form = LeftForm::Draw(DrawForm::new(DrawKind::Polyline, &app.work.doc.job));
}

pub(super) fn validate(app: &mut App) {
    circle_and_list(app);
    app.drawing.in_hand.start_xform(&app.work, &mut app.layout, app::Xform::Validate);
    app.drawing.check.validate(&mut app.work);
}

pub(super) fn dimension(app: &mut App) {
    circle_and_list(app);
    app.drawing.in_hand.start_xform(&app.work, &mut app.layout, app::Xform::Dimension);
}

/// A selected circle on a new job, the right panel open, no form on the left.
fn circle_and_list(app: &mut App) {
    app.new_file();
    samples::circle(app);
    app.machining.right_open = true;
    app.drawing.in_hand.form = LeftForm::None;
}

/// A shape selected for moving beside one selected for resizing can't be shown at once: this is the second.
pub(super) fn handles(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    app.layout.screen = app::Screen::Work;
    let id = app.work.doc.add_vector(
        vec![geom::Path::closed(geom::rect([4.0, 5.0], 4.0, 3.0, 0.2))],
        Prim::Rect { c: [4.0, 5.0], w: 4.0, h: 3.0, corner: 0.2 },
    );
    app.work.selection.shapes = vec![id];
    app.work.selection.handles_on = Some(vec![id]);
}

pub(super) fn rotate(app: &mut App) {
    app.load_sample();
    app.layout.view3d = false;
    app.machining.right = RightMode::List;
    let id = app.work.doc.vectors[0].id;
    app.work.selection.shapes = vec![id];
    app.work.selection.handles_on = Some(vec![id]);
}

pub(super) fn pencil(app: &mut App) {
    app.new_file();
    app.drawing.pictures.place_bitmap(&mut app.work, &mut app.layout, "photo".into(), "photo".into(), demo_picture());
    app.drawing.in_hand.form = app::LeftForm::None;
    app.drawing.in_hand.tool = app::Tool2::Pencil;
    app.drawing.pencil.stroke =
        (0..=120).map(|i| [100.0 + i as f64 * 3.0, 200.0 + (i as f64 * 0.08).sin() * 60.0 + if i % 3 == 0 { 0.8 } else { 0.0 }]).collect();
}

pub(super) fn anchors(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = app::LeftForm::None;
    app.drawing.in_hand.tool = app::Tool2::Pencil;
    app.drawing.pencil.stroke =
        (0..=120).map(|i| [100.0 + i as f64 * 3.0, 200.0 + (i as f64 * 0.08).sin() * 60.0 + if i % 3 == 0 { 0.8 } else { 0.0 }]).collect();
    // At the zoom the window will show, as when drawn by hand.
    app.drawing.view2d.camera.scale = 0.92;
    app.drawing.pencil.finish_pencil(&mut app.work, &app.drawing.view2d, false);
    app.drawing.in_hand.tool = app::Tool2::Nodes;
    if let Some(id) = app.work.selection.shapes.first().copied() {
        app.work.selection.picked_nodes = vec![(id, 2)];
    }
}

/// A millimetre job with a plate drawn as short straight lines: a rounded corner each side of a
/// half-round notch, and a wavy bottom.
fn stepped_plate(app: &mut App) -> u64 {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    app.work.doc.job.units = crate::project::Units::Mm;
    (app.work.doc.job.width, app.work.doc.job.height, app.work.doc.job.thickness) = (140.0, 90.0, 10.0);
    let round = |c: [f64; 2], r: f64, start: f64, sweep: f64, sides: usize| {
        (0..=sides).map(move |k| {
            let a = (start + sweep * k as f64 / sides as f64).to_radians();
            [c[0] + r * a.cos(), c[1] + r * a.sin()]
        })
    };
    let mut pts: Vec<[f64; 2]> = (0..=24).map(|k| [20.0 + 100.0 * k as f64 / 24.0, 16.0 + 5.0 * (k as f64 / 24.0 * 9.42).sin()]).collect();
    pts.extend(round([105.0, 60.0], 15.0, 0.0, 90.0, 6));
    pts.extend(round([70.0, 75.0], 14.0, 0.0, -180.0, 10));
    pts.extend(round([35.0, 60.0], 15.0, 90.0, 90.0, 6));
    let id = app.work.doc.add_vector(vec![geom::Path::closed(pts)], Prim::Free);
    app.work.selection.shapes = vec![id];
    id
}

/// The Smooth Shapes window open on a plate of short straight lines.
pub(super) fn smooth_shapes(app: &mut App) {
    stepped_plate(app);
    app.shape_windows.curve_fit.open_curve_fit(&mut app.layout);
}

/// The node tool on that plate, the two ends of one rounded corner picked.
pub(super) fn smooth_part(app: &mut App) {
    let id = stepped_plate(app);
    app.drawing.in_hand.tool = app::Tool2::Nodes;
    app.work.selection.picked_nodes = vec![(id, 25), (id, 31)];
}

/// That plate once smoothed, its few points shown.
pub(super) fn smoothed(app: &mut App) {
    stepped_plate(app);
    app.apply_smoothing();
    app.drawing.in_hand.tool = app::Tool2::Nodes;
}

/// The 3D shape form open on a selected circle.
pub(super) fn shapeform(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    let disc = app.work.doc.add_vector(vec![geom::Path::closed(geom::circle([5.0, 5.0], 2.0))], Prim::Free);
    app.work.selection.shapes = vec![disc];
    app.drawing.in_hand.form.open_shape_form(&app.work, &mut app.layout, None);
    if let LeftForm::Shape(mut f) = app.drawing.in_hand.form.clone() {
        f.base = 0.1;
        app.drawing.in_hand.form = LeftForm::Shape(f);
    }
}

/// A smooth 3D shape that fades to one side, its handles in the 3D view.
pub(super) fn shape_handles(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    app.layout.screen = app::Screen::Work;
    let oval = app.work.doc.add_vector(vec![geom::Path::closed(geom::ellipse([5.0, 5.0], 3.6, 2.6))], Prim::Free);
    app.work.selection.shapes = vec![oval];
    app.make_shape(model3d::relief::Profile::Round, Some(model3d::shaping::Curve::Smooth));
    let fade = Some(model3d::shaping::Fade { dir: 20.0, left: 0.35 });
    app.work.doc.components[0].height = 0.4;
    app.work.doc.components[0].shaping =
        model3d::shaping::Shaping { curve: Some(model3d::shaping::Curve::Smooth), fade, ..Default::default() }.boxed();
    app.work.model_dirty = true;
    app.model3d.view.cam = model::view3d::Camera { zoom: 1.0, ..model::view3d::Camera::look(-30.0, 60.0) };
}

pub(super) fn sketchcard(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    let (w, h) = (app.work.doc.job.width, app.work.doc.job.height);
    let id = app.work.doc.add_vector(vec![geom::Path::closed(geom::rect([w * 0.4, h * 0.5], w / 4.0, h / 4.0, 0.0))], Prim::Free);
    app.work.selection.shapes = vec![id];
    app.work.selection.handles_on = Some(vec![id]);
    app.work.selection.set_rotation_centre(Some([w * 0.4 + w / 8.0, h * 0.5 + h / 8.0]));
    app.work.selection.keep_rotate_centre = true;
    app.layout.left_tab = app::LeftTab::Drawing;
}

pub(super) fn guideprops(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    let (w, h) = (app.work.doc.job.width, app.work.doc.job.height);
    app.work.doc.add_vector(vec![geom::Path::closed(geom::rect([w * 0.5, h * 0.5], w / 3.0, h / 3.0, 0.0))], Prim::Free);
    app.work.doc.guides.push(crate::project::Guide::straight(false, h / 3.0));
    let mut g = crate::project::Guide::straight(true, w / 3.0);
    g.pivot = h / 3.0;
    g.set_angle(60.0);
    app.work.doc.guides.push(g);
    app.drawing.guides.open = Some(1);
}
