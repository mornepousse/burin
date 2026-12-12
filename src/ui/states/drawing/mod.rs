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
mod edits;
mod shapes;
mod sketch;
mod text;

pub(super) use codes::{code, code_bars, code_contact, code_copies, code_list, code_narrow, code_remarks, code_search, code_wrong};
pub(super) use edits::{
    edit_turned_text, editcircle, editpolygon, railpairs, railsweep, sweep, tee_after, tee_before, trim_after, trim_before,
};
pub(super) use shapes::{
    align, anchors, array, dimension, guideprops, handles, lines, move_screen, paths2d, pencil, rotate, shape_handles, shapeform,
    sketchcard, smooth_part, smooth_shapes, smoothed, validate,
};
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
    app.drawing.measure.inspected = Some(drawing::measure::Inspected { vector: app.work.doc.vectors[0].id(), path: 0, edge });
}

/// A rounded rectangle on a new job, the measure tool in hand. Returns the job's width and height.
fn measure_tool(app: &mut App) -> (f64, f64) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    let (w, h) = (app.work.doc.job.width(), app.work.doc.job.height());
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
