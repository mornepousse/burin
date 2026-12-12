//! Screens of shapes being moved and arranged: paths in 2D, moving, aligning, arrays, lines,
//! validating, dimensions, handles, turning, the pencil, anchors and smoothing.

use super::*;

pub(in crate::ui::states) fn paths2d(app: &mut App) {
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

pub(in crate::ui::states) fn move_screen(app: &mut App) {
    circle_and_list(app);
    app.drawing.in_hand.start_xform(&app.work, &mut app.layout, app::Xform::Move);
}

pub(in crate::ui::states) fn align(app: &mut App) {
    circle_and_list(app);
    app.drawing.in_hand.start_xform(&app.work, &mut app.layout, app::Xform::Align);
}

pub(in crate::ui::states) fn array(app: &mut App) {
    circle_and_list(app);
    app.drawing.in_hand.start_xform(&app.work, &mut app.layout, app::Xform::BlockCopy);
}

pub(in crate::ui::states) fn lines(app: &mut App) {
    circle_and_list(app);
    app.drawing.in_hand.form = LeftForm::Draw(DrawForm::new(DrawKind::Polyline, &app.work.doc.job));
}

pub(in crate::ui::states) fn validate(app: &mut App) {
    circle_and_list(app);
    app.drawing.in_hand.start_xform(&app.work, &mut app.layout, app::Xform::Validate);
    app.drawing.check.validate(&mut app.work);
}

pub(in crate::ui::states) fn dimension(app: &mut App) {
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
pub(in crate::ui::states) fn handles(app: &mut App) {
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

pub(in crate::ui::states) fn rotate(app: &mut App) {
    app.load_sample();
    app.layout.view3d = false;
    app.machining.right = RightMode::List;
    let id = app.work.doc.vectors[0].id();
    app.work.selection.shapes = vec![id];
    app.work.selection.handles_on = Some(vec![id]);
}

pub(in crate::ui::states) fn pencil(app: &mut App) {
    app.new_file();
    app.drawing.pictures.place_bitmap(&mut app.work, &mut app.layout, "photo".into(), "photo".into(), demo_picture());
    app.drawing.in_hand.form = app::LeftForm::None;
    app.drawing.in_hand.tool = app::Tool2::Pencil;
    app.drawing.pencil.stroke =
        (0..=120).map(|i| [100.0 + i as f64 * 3.0, 200.0 + (i as f64 * 0.08).sin() * 60.0 + if i % 3 == 0 { 0.8 } else { 0.0 }]).collect();
}

pub(in crate::ui::states) fn anchors(app: &mut App) {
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
    app.work.doc.job.set_width(140.0);
    app.work.doc.job.set_height(90.0);
    app.work.doc.job.set_thickness(10.0);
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
pub(in crate::ui::states) fn smooth_shapes(app: &mut App) {
    stepped_plate(app);
    app.shape_windows.curve_fit.open_curve_fit(&mut app.layout);
}

/// The node tool on that plate, the two ends of one rounded corner picked.
pub(in crate::ui::states) fn smooth_part(app: &mut App) {
    let id = stepped_plate(app);
    app.drawing.in_hand.tool = app::Tool2::Nodes;
    app.work.selection.picked_nodes = vec![(id, 25), (id, 31)];
}

/// That plate once smoothed, its few points shown.
pub(in crate::ui::states) fn smoothed(app: &mut App) {
    stepped_plate(app);
    app.apply_smoothing();
    app.drawing.in_hand.tool = app::Tool2::Nodes;
}

/// The 3D shape form open on a selected circle.
pub(in crate::ui::states) fn shapeform(app: &mut App) {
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
pub(in crate::ui::states) fn shape_handles(app: &mut App) {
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

pub(in crate::ui::states) fn sketchcard(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    let (w, h) = (app.work.doc.job.width(), app.work.doc.job.height());
    let id = app.work.doc.add_vector(vec![geom::Path::closed(geom::rect([w * 0.4, h * 0.5], w / 4.0, h / 4.0, 0.0))], Prim::Free);
    app.work.selection.shapes = vec![id];
    app.work.selection.handles_on = Some(vec![id]);
    app.work.selection.set_rotation_centre(Some([w * 0.4 + w / 8.0, h * 0.5 + h / 8.0]));
    app.work.selection.keep_rotate_centre = true;
    app.layout.left_tab = app::LeftTab::Drawing;
}

pub(in crate::ui::states) fn guideprops(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    let (w, h) = (app.work.doc.job.width(), app.work.doc.job.height());
    app.work.doc.add_vector(vec![geom::Path::closed(geom::rect([w * 0.5, h * 0.5], w / 3.0, h / 3.0, 0.0))], Prim::Free);
    app.work.doc.guides.push(crate::project::Guide::straight(false, h / 3.0));
    let mut g = crate::project::Guide::straight(true, w / 3.0);
    g.pivot = h / 3.0;
    g.set_angle(60.0);
    app.work.doc.guides.push(g);
    app.drawing.guides.open = Some(1);
}
