//! The screens of sheets, pieces and nesting.

use crate::geom;
use crate::project::Prim;
use crate::ui::drawing::selection_edit::groups;
use crate::ui::*;
use app::LeftForm;

pub(super) fn nestshape(app: &mut App) {
    app.new_file();
    // Triangles, L shapes and rings nested by their true shape, turning and mirroring.
    let mut ids = Vec::new();
    for k in 0..6 {
        let (x, y) = (0.3 + k as f64 * 1.6, 9.5);
        ids.push(app.work.doc.add_vector(vec![geom::Path::closed(vec![[x, y - 3.0], [x + 3.0, y - 3.0], [x, y]])], Prim::Free));
    }
    for k in 0..4 {
        let (x, y) = (0.3 + k as f64 * 2.4, 5.5);
        ids.push(app.work.doc.add_vector(
            vec![geom::Path::closed(vec![[x, y - 2.5], [x + 2.0, y - 2.5], [x + 2.0, y - 1.7], [x + 0.8, y - 1.7], [x + 0.8, y], [x, y]])],
            Prim::Free,
        ));
    }
    for k in 0..3 {
        let c = [1.5 + k as f64 * 3.0, 1.2];
        ids.push(
            app.work.doc.add_vector(vec![geom::Path::closed(geom::circle(c, 1.0)), geom::Path::closed(geom::circle(c, 0.6))], Prim::Free),
        );
    }
    app.work.selection.shapes = ids;
    app.drawing.in_hand.start_xform(&app.work, &mut app.layout, app::Xform::Nest);
    if let LeftForm::Xform(f) = &mut app.drawing.in_hand.form {
        f.by_shape = true;
        f.nest_turn = true;
        f.nest_mirror = true;
    }
    app.drawing.apply_xform(&mut app.work, &mut app.model3d);
}

pub(super) fn nestfill(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    let frame = vec![geom::Path::closed(geom::rect([3.0, 6.5], 4.5, 4.5, 0.3)), geom::Path::closed(geom::circle([3.0, 6.5], 1.4))];
    let mut ids = vec![app.work.doc.add_vector(frame, Prim::Free)];
    ids.push(app.work.doc.add_vector(vec![geom::Path::closed(geom::circle([8.0, 2.0], 0.6))], Prim::Free));
    app.work.doc.nest_fill.insert(ids[1]);
    app.work.selection.shapes = ids;
    app.drawing.in_hand.start_xform(&app.work, &mut app.layout, app::Xform::Nest);
}

pub(super) fn nestoutline(app: &mut App) {
    app.new_file();
    // Parts nested inside a round outline chosen last.
    let mut ids: Vec<u64> = (0..14)
        .map(|k| {
            app.work.doc.add_vector(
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
    ids.push(app.work.doc.add_vector(vec![geom::Path::closed(geom::circle([5.0, 4.0], 3.6))], Prim::Free));
    app.work.selection.shapes = ids;
    app.drawing.in_hand.start_xform(&app.work, &mut app.layout, app::Xform::Nest);
    if let LeftForm::Xform(f) = &mut app.drawing.in_hand.form {
        f.into_boundary = true;
    }
    app.drawing.apply_xform(&mut app.work, &mut app.model3d);
}

pub(super) fn partinpart(app: &mut App) {
    app.new_file();
    // Two frames and a handful of small squares: the squares go in the frames' holes.
    let mut ids = Vec::new();
    for k in 0..2 {
        let c = [3.0 + k as f64 * 4.0, 7.0];
        ids.push(app.work.doc.add_vector(
            vec![geom::Path::closed(geom::rect(c, 4.0, 4.0, 0.0)), geom::Path::closed(geom::rect(c, 3.0, 3.0, 0.0))],
            Prim::Free,
        ));
    }
    for k in 0..9 {
        ids.push(app.work.doc.add_vector(vec![geom::Path::closed(geom::circle([1.0 + k as f64 * 1.0, 2.0], 0.45))], Prim::Free));
    }
    app.work.selection.shapes = ids;
    app.drawing.in_hand.start_xform(&app.work, &mut app.layout, app::Xform::Nest);
    if let LeftForm::Xform(f) = &mut app.drawing.in_hand.form {
        f.part_in_part = true;
    }
    app.drawing.apply_xform(&mut app.work, &mut app.model3d);
}

pub(super) fn nestturn(app: &mut App) {
    app.new_file();
    app.work.doc.job.set_height(5.0);
    // Parts taller than the sheet, turned to lie along the rows.
    let ids: Vec<u64> = (0..3)
        .map(|k| app.work.doc.add_vector(vec![geom::Path::closed(geom::rect([2.0 + k as f64 * 1.5, 2.5], 1.0, 6.0, 0.0))], Prim::Free))
        .collect();
    app.work.selection.shapes = ids;
    app.drawing.in_hand.start_xform(&app.work, &mut app.layout, app::Xform::Nest);
    if let LeftForm::Xform(f) = &mut app.drawing.in_hand.form {
        f.nest_turn = true;
    }
    app.drawing.apply_xform(&mut app.work, &mut app.model3d);
}

pub(super) fn nestsheets(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    // Twelve 3 inch squares nested on a 10 inch sheet: the ones that don't fit go on sheet 2.
    let mut ids = Vec::new();
    for k in 0..12 {
        let c = [1.0 + (k % 4) as f64 * 0.5, 1.0 + (k / 4) as f64 * 0.5];
        ids.push(app.work.doc.add_vector(vec![geom::Path::closed(geom::rect(c, 3.0, 3.0, 0.0))], Prim::Free));
    }
    app.work.selection.shapes = ids;
    app.drawing.in_hand.start_xform(&app.work, &mut app.layout, app::Xform::Nest);
    app.drawing.apply_xform(&mut app.work, &mut app.model3d);
    app.drawing.in_hand.form = LeftForm::None;
    app.drawing.view2d.show_sheet(&mut app.work, &mut app.model3d, 1);
    app.layout.left_tab = app::LeftTab::Layers;
}

pub(super) fn sheets(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    // Two sheets: a circle on the first, a row of squares on the second, which shows.
    let unit = if app.work.doc.job.units == crate::project::Units::Mm { 25.4 } else { 1.0 };
    let (c, r) = ([8.0 * unit, 6.0 * unit], 3.0 * unit);
    app.work.doc.add_vector(vec![geom::Path::closed(geom::circle(c, r))], Prim::Circle { c, r });
    app.drawing.view2d.add_sheet(&mut app.work, &mut app.model3d);
    // The second sheet is a narrower board of its own, its zero in its middle.
    let k = if app.work.doc.job.units == crate::project::Units::Mm { 25.4 } else { 1.0 };
    app.work.doc.job.set_width(12.0 * k);
    app.work.doc.job.set_height(9.0 * k);
    app.work.doc.job.set_thickness(0.25 * k);
    app.work.doc.job.datum = crate::project::Datum::Centre;
    for i in 0..3 {
        app.work
            .doc
            .add_vector(vec![geom::Path::closed(geom::rect([(2.5 + 3.5 * i as f64) * k, 4.5 * k], 2.0 * k, 2.0 * k, 0.0))], Prim::Free);
    }
    app.work.selection.shapes.clear();
    app.layout.left_tab = app::LeftTab::Layers;
}

/// A piece with one of its shapes selected, on a layer with a long name.
pub(super) fn piece(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    app.layout.screen = app::Screen::Work;
    app.work.doc.layers[0].name = "vue_du_solide_percages_et_decoupe".into();
    let plate = app.work.doc.add_vector(
        vec![geom::Path::closed(geom::rect([3.2, 6.0], 4.0, 3.0, 0.2))],
        Prim::Rect { c: [3.2, 6.0], w: 4.0, h: 3.0, corner: 0.2 },
    );
    let mut holes = Vec::new();
    for c in [[2.0, 5.2], [4.4, 5.2], [2.0, 6.8], [4.4, 6.8]] {
        holes.push(app.work.doc.add_vector(vec![geom::Path::closed(geom::circle(c, 0.2))], Prim::Circle { c, r: 0.2 }));
    }
    let c = [7.5, 3.0];
    app.work.doc.add_vector(vec![geom::Path::closed(geom::circle(c, 1.0))], Prim::Circle { c, r: 1.0 });
    app.work.selection.shapes = holes.iter().copied().chain([plate]).collect();
    groups::make_piece(&mut app.work, &mut app.drawing.rules);
    app.work.selection.shapes = vec![holes[1]];
}
