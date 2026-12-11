//! The screens of sketches: rules between shapes, dimensions, and sizes that follow variables.

use crate::project::constraints::{DimMode, Kind};
use crate::project::{Elem, Prim};
use crate::ui::drawing::edit::dimensions;
use crate::ui::drawing::selection_edit::groups;
use crate::ui::*;
use crate::{formula, geom};
use app::LeftForm;

pub(in crate::ui::states) fn sketch(app: &mut App) {
    app.new_file();
    app.drawing.left = LeftForm::None;
    app.machining.right_open = false;
    // Sized for the job's units, so it shows at a readable size.
    let k = if app.work.doc.job.units == crate::project::Units::Mm { 40.0 } else { 1.0 };
    let plate = app.work.doc.add_vector(
        vec![geom::Path::closed(geom::rect([5.0 * k, 5.0 * k], 7.0 * k, 5.0 * k, 0.0))],
        Prim::Rect { c: [5.0 * k, 5.0 * k], w: 7.0 * k, h: 5.0 * k, corner: 0.0 },
    );
    let (c, r) = ([5.0 * k, 5.0 * k], 1.0 * k);
    let hole = app.work.doc.add_vector(vec![geom::Path::closed(geom::circle(c, r))], Prim::Circle { c, r });
    app.work.doc.new_construction = true;
    let axis = app.work.doc.add_vector(vec![geom::Path::open(vec![[5.0 * k, 1.5 * k], [5.0 * k, 8.5 * k]])], Prim::Free);
    app.work.doc.new_construction = false;
    let side = |seg| Elem::Seg { v: plate, path: 0, seg };
    app.drawing.rules.add_constraint(&mut app.work, Kind::Fixed, vec![Elem::Node { v: plate, path: 0, node: 0 }]);
    app.drawing.rules.make_dimension(&mut app.work, &mut app.drawing.dim, &[side(0)], DimMode::Smart);
    app.drawing.rules.make_dimension(&mut app.work, &mut app.drawing.dim, &[side(1)], DimMode::Smart);
    app.drawing.rules.make_dimension(&mut app.work, &mut app.drawing.dim, &[Elem::Round { v: hole }], DimMode::Smart);
    app.drawing.rules.add_constraint(&mut app.work, Kind::Vertical, vec![Elem::Seg { v: axis, path: 0, seg: 0 }]);
    app.drawing.rules.add_constraint(
        &mut app.work,
        Kind::PointOnLine,
        vec![Elem::Centre { v: hole }, Elem::Seg { v: axis, path: 0, seg: 0 }],
    );
    app.drawing.dim.edit = None;
    app.work.selection.shapes.clear();
    app.drawing.start_constraint_form(&app.work, &mut app.layout);
    app.drawing.rules.open = std::env::var_os("BURIN_RULES").is_some();
    if app.drawing.rules.open {
        app.work.selection.shapes = vec![plate];
    }
}

pub(in crate::ui::states) fn dimension_handles(app: &mut App) {
    app.new_file();
    app.drawing.left = LeftForm::None;
    app.layout.screen = app::Screen::Work;
    app.work.doc.add_vector(
        vec![geom::Path::closed(geom::rect([4.0, 5.0], 4.0, 3.0, 0.0))],
        Prim::Rect { c: [4.0, 5.0], w: 4.0, h: 3.0, corner: 0.0 },
    );
    let mut f = app::XformForm::new(app::Xform::Dimension, &app.work.doc.job);
    (f.size, f.distance) = (0.35, 0.8);
    dimensions::add_dimension(&mut app.work, [2.0, 6.5], [6.0, 6.5], drawing::types::DimKind::Length, &f);
}

pub(in crate::ui::states) fn varshape(app: &mut App) {
    app.new_file();
    let _ = app.set_variables(vec![
        formula::Variable { name: "len".into(), value: 200.0 },
        formula::Variable { name: "margin".into(), value: 40.0 },
    ]);
    app.start_draw(crate::project::DrawKind::Rect);
    if let LeftForm::Draw(f) = &mut app.drawing.left {
        f.anchor = crate::project::Datum::BottomLeft;
        f.formulas.insert("w".into(), "{len}".into());
        f.formulas.insert("h".into(), "{len}/2".into());
        f.formulas.insert("x".into(), "{margin}".into());
        f.formulas.insert("y".into(), "{margin}".into());
        (f.w, f.h) = (200.0, 100.0);
        f.c = [140.0, 90.0];
    }
    app.drawing.apply_draw(&mut app.work, &mut app.shape_windows.codes);
    let _ = app.set_variables(vec![
        formula::Variable { name: "len".into(), value: 300.0 },
        formula::Variable { name: "margin".into(), value: 40.0 },
    ]);
    let id = app.work.doc.vectors[0].id;
    app.work.selection.shapes = vec![id];
    app.start_draw(crate::project::DrawKind::Rect);
}

pub(in crate::ui::states) fn varcopy(app: &mut App) {
    app.new_file();
    app.drawing.left = LeftForm::None;
    let _ = app.set_variables(vec![formula::Variable { name: "a".into(), value: 40.0 }]);
    let mut f = crate::project::DrawForm::new(crate::project::DrawKind::Rect, &app.work.doc.job);
    (f.w, f.h, f.c) = (40.0, 30.0, [80.0, 300.0]);
    f.formulas.insert("w".into(), "{a}".into());
    app.drawing.left = LeftForm::Draw(f);
    app.drawing.apply_draw(&mut app.work, &mut app.shape_windows.codes);
    app.drawing.left = LeftForm::None;
    let rect = app.work.doc.vectors[0].id;
    let label = Prim::Text { at: [62.0, 270.0], height: 10.0, text: "##nom## {a}".into(), style: Default::default() };
    let text = app.work.doc.add_vector(label.paths(), label);
    app.work.selection.shapes = vec![rect, text];
    // Grouped, as a frame and its text often are (the person's report, picture 28).
    groups::group_selected(&mut app.work, &mut app.drawing.rules);
    app.shape_windows.open_var_copy(&mut app.work);
    if let Some(f) = app.shape_windows.var_copy.as_mut() {
        f.copies.steps = vec![("a".into(), 10.0)];
        f.copies.data = "nom;prenom\nMartin;Anne\nDurand;Paul\nPetit;Lea\n".into();
        (f.copies.cols, f.copies.rows, f.copies.dx, f.copies.dy, f.copies.use_offset) = (3, 2, 110.0, 80.0, true);
    }
    if let Some(f) = app.shape_windows.var_copy.clone() {
        let _ = app.make_var_copies(&f);
    }
    app.shape_windows.var_copy = app.shape_windows.var_copy.take();
    app.shape_windows.open_var_copy(&mut app.work);
    if let Some(f) = app.shape_windows.var_copy.as_mut() {
        f.copies.steps = vec![("a".into(), 10.0)];
        f.copies.data = "nom;prenom\nMartin;Anne\nDurand;Paul\nPetit;Lea\n".into();
    }
}

pub(in crate::ui::states) fn anglearc(app: &mut App) {
    app.new_file();
    app.drawing.left = LeftForm::None;
    let k = if app.work.doc.job.units == crate::project::Units::Mm { 40.0 } else { 1.0 };
    let a = app.work.doc.add_vector(vec![geom::Path::open(vec![[3.0 * k, 6.0 * k], [9.0 * k, 6.0 * k]])], Prim::Free);
    let b = app.work.doc.add_vector(vec![geom::Path::open(vec![[3.0 * k, 1.0 * k], [3.0 * k, 6.0 * k]])], Prim::Free);
    let c = app.work.doc.add_vector(vec![geom::Path::open(vec![[10.0 * k, 2.0 * k], [13.0 * k, 7.0 * k]])], Prim::Free);
    let d = app.work.doc.add_vector(vec![geom::Path::open(vec![[10.0 * k, 2.0 * k], [14.0 * k, 2.5 * k]])], Prim::Free);
    let seg = |v| Elem::Seg { v, path: 0, seg: 0 };
    app.drawing.rules.add_constraint(&mut app.work, Kind::Angle, vec![seg(a), seg(b)]);
    app.drawing.rules.add_constraint(&mut app.work, Kind::Angle, vec![seg(c), seg(d)]);
    app.work.selection.shapes.clear();
}
