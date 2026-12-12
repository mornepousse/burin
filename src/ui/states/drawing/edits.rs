//! Screens of shapes being changed: rails and sweeps, trimming, a tee joined, circles, polygons
//! and turned texts edited.

use super::*;

pub(in crate::ui::states) fn railpairs(app: &mut App) {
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

pub(in crate::ui::states) fn railsweep(app: &mut App) {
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

pub(in crate::ui::states) fn trim_before(app: &mut App) {
    plate_and_line_to_trim(app);
}

pub(in crate::ui::states) fn trim_after(app: &mut App) {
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

pub(in crate::ui::states) fn tee_before(app: &mut App) {
    joined_tee(app);
    app.work.selection.shapes.clear();
    app.drawing.start_constraint_form(&app.work, &mut app.layout);
}

pub(in crate::ui::states) fn tee_after(app: &mut App) {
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

pub(in crate::ui::states) fn sweep(app: &mut App) {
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

pub(in crate::ui::states) fn editcircle(app: &mut App) {
    app.new_file();
    app.confirm_job();
    let circle = Prim::Circle { c: [4.0, 6.0], r: 1.5 };
    let id = app.work.doc.add_vector(circle.paths(), circle);
    app.work.selection.shapes = vec![id];
    app.start_draw(DrawKind::Circle);
}

pub(in crate::ui::states) fn editpolygon(app: &mut App) {
    app.new_file();
    app.confirm_job();
    let hexagon = Prim::Polygon { c: [6.0, 4.0], r: 2.0, sides: 6 };
    let id = app.work.doc.add_vector(hexagon.paths(), hexagon);
    app.work.selection.shapes = vec![id];
    app.edit_selected_shape();
}

pub(in crate::ui::states) fn edit_turned_text(app: &mut App) {
    app.new_file();
    app.confirm_job();
    let text = Prim::Text { at: [2.0, 3.0], height: 1.5, text: "Burin".into(), style: Default::default() };
    let id = app.work.doc.add_vector(text.paths(), text);
    app.work.selection.shapes = vec![id];
    app.work.map_selected(|p| [p[0] * 1.3, p[1]]);
    arranging::turn_selected(&mut app.work, 30.0);
    app.edit_selected_shape();
}
