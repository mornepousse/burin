//! Document variables, and copies in a grid, with variables or from data.

use super::*;

#[test]
fn a_depth_typed_as_a_sum_follows_the_document_variables() {
    let mut h = job_with_square([4.0, 4.0]);
    h.state_mut().work.doc.variables = vec![crate::formula::Variable { name: "depth".into(), value: 0.4 }].into();
    h.state_mut().start_op(crate::cam::toolpath::OpKind::Profile);
    if let RightMode::Op { op, .. } = &mut h.state_mut().machining.right {
        op.cut_depth = 0.371;
    }
    h.run();
    h.get_all_by_value("0.371").next().unwrap().focus();
    h.run();
    for _ in 0..6 {
        h.key_press(egui::Key::Backspace);
    }
    h.run();
    h.get_all_by_value("").find(|n| n.is_focused()).unwrap().type_text("{depth}/2");
    h.run();
    h.run();
    let RightMode::Op { op, .. } = &h.state().machining.right else { panic!("the toolpath form is open") };
    assert!((op.cut_depth - 0.2).abs() < 1e-9, "worked out: {}", op.cut_depth);
    assert_eq!(op.formulas.cut_depth, "{depth}/2", "the sum is kept");
    h.state_mut().calculate_op();
    h.run();
    let behind = h.state_mut().set_variables(vec![crate::formula::Variable { name: "depth".into(), value: 0.6 }]).unwrap();
    assert_eq!(behind.len(), 1, "the toolpath using it needs recalculating");
    assert!((h.state().work.doc.toolpaths[0].op.cut_depth - 0.3).abs() < 1e-9);
    let broken = h.state_mut().set_variables(Vec::new());
    assert!(broken.is_err(), "a sum would lose its variable");
    assert_eq!(h.state().work.doc.variables.len(), 1, "nothing changed then");
}

/// Copies in a grid can go left and down.
#[test]
fn grid_copies_go_the_way_asked() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().start_xform(Xform::BlockCopy);
    if let LeftForm::Xform(f) = &mut h.state_mut().drawing.in_hand.form {
        (f.rows, f.cols, f.dx, f.dy, f.use_offset, f.copy_left, f.copy_down) = (2, 2, 1.0, 1.0, false, true, true);
    }
    h.run();
    h.state_mut().apply_xform();
    let lows: Vec<[f64; 2]> = h.state().work.doc.vectors.iter().map(|v| crate::geom::bbox(&v.paths).unwrap().0).collect();
    assert_eq!(lows.len(), 4);
    let (minx, miny) = lows.iter().fold((f64::MAX, f64::MAX), |(a, b), p| (a.min(p[0]), b.min(p[1])));
    assert!((minx - (4.0 - 3.0)).abs() < 1e-9 && (miny - (4.0 - 3.0)).abs() < 1e-9, "left and down by size + gap: {lows:?}");
}

/// Plates from data, as the person asked: one design laid out in rows and
/// columns, each plate's text from a line of data.
#[test]
fn plates_from_data_lay_out_the_design_and_fill_its_texts() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let a = h.state_mut();
    a.work.doc.job.units = crate::project::Units::Mm;
    (a.work.doc.job.width, a.work.doc.job.height) = (400.0, 400.0);
    let frame = a.work.doc.add_vector(
        vec![crate::geom::Path::closed(crate::geom::rect([60.0, 50.0], 114.0, 98.0, 0.0))],
        Prim::Rect { c: [60.0, 50.0], w: 114.0, h: 98.0, corner: 0.0 },
    );
    let prim = Prim::Text { at: [20.0, 40.0], height: 20.0, text: "Name".into(), style: Default::default() };
    let text = a.work.doc.add_vector(prim.paths(), prim);
    a.work.selection.shapes = vec![frame, text];
    a.open_plates();
    let mut f = a.shape_windows.plates.take().unwrap();
    f.plates.data = "Anna\nBob\nChloé\n".into();
    f.plates.margins = [10.0; 4];
    f.plates.gaps = [5.0, 5.0];
    f.plates.texts[0].2 = crate::project::series::plates::Fill::Column(0);
    a.make_plates(&f).unwrap();
    h.run();
    let a = h.state();
    let texts: Vec<String> = a
        .work
        .doc
        .vectors
        .iter()
        .filter_map(|v| match &v.prim {
            Prim::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(texts, ["Anna", "Bob", "Chloé"]);
    assert_eq!(a.work.doc.vectors.len(), 6, "three plates of two shapes");
    let boxes: Vec<([f64; 2], [f64; 2])> =
        a.work.doc.vectors.iter().filter(|v| matches!(v.prim, Prim::Rect { .. })).map(|v| crate::geom::bbox(&v.paths).unwrap()).collect();
    assert!((boxes[0].0[0] - 10.0).abs() < 1e-6 && (boxes[0].1[1] - 390.0).abs() < 1e-6, "the first at the top left: {:?}", boxes[0]);
    assert!((boxes[1].0[0] - 129.0).abs() < 1e-6, "the next to its right: {:?}", boxes[1]);
}

/// The person's request: the document's variables open from an icon in the Draw panel.
#[test]
fn the_document_variables_open_from_the_draw_panel() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().layout.left_tab = crate::ui::app::LeftTab::Drawing;
    h.run();
    click(&mut h, "Document Variables...");
    assert!(h.state().shape_windows.variables_form.is_some());
}

/// The person's request: changing a variable changes the shapes and dimensions typed with it,
/// not only what is typed afterwards.
#[test]
fn changing_a_variable_redraws_what_uses_it() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().set_variables(vec![crate::formula::Variable { name: "len".into(), value: 3.0 }]).unwrap();
    // A rectangle typed with {len} wide and {len}/2 high, its corner at x = 1.
    let mut f = crate::project::DrawForm::new(crate::project::DrawKind::Rect, &h.state().work.doc.job);
    f.w = 3.0;
    f.h = 1.5;
    f.anchor = crate::project::Datum::BottomLeft;
    f.c = [2.5, 2.75];
    f.formulas.insert("w".into(), "{len}".into());
    f.formulas.insert("h".into(), "{len}/2".into());
    f.formulas.insert("x".into(), "1".into());
    h.state_mut().drawing.in_hand.form = LeftForm::Draw(f);
    h.state_mut().apply_draw();
    let rect = h.state().work.doc.vectors[0].id;
    // A toolpath cuts it.
    let mut op = crate::cam::toolpath::blank_op(
        crate::cam::toolpath::OpKind::Profile,
        "Outline".into(),
        crate::cam::toolpath::default_tools()[0].clone(),
        0.1,
        Vec::new(),
    );
    op.source = vec![rect];
    h.state_mut().work.doc.toolpaths.push(crate::project::Toolpath {
        group: None,
        op,
        visible: true,
        color: [0, 0, 0],
        moves: Default::default(),
        kept_moves: None,
        kept_steps: None,
        face: 0,
        sheet: 0,
    });
    // A line with a dimension typed as {len}*2.
    let line = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::open(vec![[2.0, 8.0], [6.0, 8.0]])], Prim::Free);
    assert!(h.state_mut().make_dimension(&[Elem::Seg { v: line, path: 0, seg: 0 }], DimMode::Smart));
    h.run();
    h.state_mut().drawing.rules.dim.text = "{len}*2".into();
    h.run();
    click(&mut h, "Set Value");
    assert_eq!(h.state().work.doc.constraints[0].formula, "{len}*2");
    let length = |h: &Harness<'static, App>| {
        let v = h.state().work.doc.vectors.iter().find(|v| v.id == line).unwrap();
        let (a, b) = (v.paths[0].pts[0], v.paths[0].pts[1]);
        (b[0] - a[0]).hypot(b[1] - a[1])
    };
    assert!((length(&h) - 6.0).abs() < 1e-6, "{}", length(&h));
    // len becomes 4: the rectangle is 4 by 2, its corner still at x = 1; the line 8 long.
    let behind = h.state_mut().set_variables(vec![crate::formula::Variable { name: "len".into(), value: 4.0 }]).unwrap();
    let (lo, hi) = crate::geom::bbox(&h.state().work.doc.vectors.iter().find(|v| v.id == rect).unwrap().paths).unwrap();
    assert!((hi[0] - lo[0] - 4.0).abs() < 1e-9 && (hi[1] - lo[1] - 2.0).abs() < 1e-9, "{lo:?} {hi:?}");
    let zero = h.state().work.doc.job.origin();
    assert!((lo[0] - zero[0] - 1.0).abs() < 1e-9, "{lo:?}");
    assert!((length(&h) - 8.0).abs() < 1e-6, "{}", length(&h));
    assert_eq!(behind, ["Outline"], "the toolpath on the rectangle is to be recalculated");
    // Opened again, the form shows the sums.
    h.state_mut().work.selection.shapes = vec![rect];
    h.state_mut().start_draw(crate::project::DrawKind::Rect);
    match &h.state().drawing.in_hand.form {
        LeftForm::Draw(f) => assert_eq!(f.formulas.get("w").map(String::as_str), Some("{len}")),
        _ => panic!("the rectangle's form"),
    }
    // A value the sums can't take leaves everything as it was.
    let err = h.state_mut().set_variables(vec![]);
    assert!(err.is_err());
    assert_eq!(h.state().work.doc.variables.len(), 1);
}

/// The person's report: a square with a circle whose diameter is a dimension typed with a variable
/// didn't change in the copies. The rules go with each copy and take the copy's value.
#[test]
fn copies_with_variables_follow_a_dimension_typed_with_a_variable() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let square =
        h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([20.0, 20.0], 30.0, 30.0, 0.0))], Prim::Free);
    let circle = Prim::Circle { c: [20.0, 20.0], r: 5.0 };
    let round = h.state_mut().work.doc.add_vector(circle.paths(), circle);
    h.run();
    // Its diameter dimensioned as {d}: the variable is made with the diameter it has (10).
    assert!(h.state_mut().make_dimension(&[Elem::Round { v: round }], DimMode::Smart));
    h.run();
    h.state_mut().drawing.rules.dim.text = "{d}".into();
    h.run();
    click(&mut h, "Set Value");
    assert_eq!(h.state().work.doc.variables.iter().find(|v| v.name == "d").map(|v| v.value), Some(10.0));
    // Two copies with d stepping by 5.
    h.state_mut().work.selection.shapes = vec![square, round];
    h.state_mut().open_var_copy();
    {
        let f = h.state_mut().shape_windows.var_copy.as_mut().unwrap();
        f.copies.steps = vec![("d".into(), 5.0)];
        // Three columns on one line: the square and circle, then two copies beside them.
        (f.copies.cols, f.copies.rows, f.copies.dx, f.copies.dy, f.copies.use_offset) = (3, 1, 50.0, 50.0, true);
    }
    h.run();
    click(&mut h, "Make the copies");
    assert!(h.state().shape_windows.var_copy.is_none(), "{:?}", h.state().shape_windows.var_copy.as_ref().and_then(|f| f.problem.clone()));
    let diameters: Vec<f64> = h
        .state()
        .work
        .doc
        .vectors
        .iter()
        .filter(|v| matches!(v.prim, Prim::Circle { .. }) || crate::geom::as_circle(&v.paths[0]).is_some())
        .map(|v| crate::geom::as_circle(&v.paths[0]).unwrap().1 * 2.0)
        .collect();
    assert_eq!(diameters.len(), 3);
    assert!(
        (diameters[0] - 10.0).abs() < 1e-3 && (diameters[1] - 15.0).abs() < 1e-3 && (diameters[2] - 20.0).abs() < 1e-3,
        "{diameters:?}"
    );
    // The copies keep their own size: changing d later changes only the first.
    assert!(h.state().work.doc.constraints.iter().filter(|c| !c.formula.is_empty()).count() == 1);
}

/// The person's request: Copy with Variables takes the settings of Copies in a grid: the way the
/// columns and rows go, the shift of each row or column, and grouping.
#[test]
fn copies_with_variables_go_the_way_asked_and_can_be_grouped() {
    let mut h = job_with_square([5.0, 5.0]);
    let id = h.state().work.doc.vectors[0].id;
    let (lo, _) = crate::geom::bbox(&h.state().work.doc.vectors[0].paths).unwrap();
    h.state_mut().work.selection.shapes = vec![id];
    h.state_mut().open_var_copy();
    {
        let f = h.state_mut().shape_windows.var_copy.as_mut().unwrap();
        (
            f.copies.cols,
            f.copies.rows,
            f.copies.dx,
            f.copies.dy,
            f.copies.use_offset,
            f.copies.copy_left,
            f.copies.copy_down,
            f.copies.group,
        ) = (2, 2, 10.0, 10.0, true, true, true, true);
    }
    h.run();
    click(&mut h, "Make the copies");
    // One group: the square and its three copies, to the left and below it.
    let doc = &h.state().work.doc;
    assert_eq!(doc.vectors.len(), 1, "grouped");
    assert_eq!(doc.vectors[0].members.len(), 4);
    let corners: Vec<[f64; 2]> = doc.vectors[0].members.iter().map(|m| crate::geom::bbox(&m.paths).unwrap().0).collect();
    for want in [[lo[0] - 10.0, lo[1]], [lo[0], lo[1] - 10.0], [lo[0] - 10.0, lo[1] - 10.0]] {
        assert!(corners.iter().any(|c| (c[0] - want[0]).abs() < 1e-9 && (c[1] - want[1]).abs() < 1e-9), "{want:?} in {corners:?}");
    }
}

/// The person's report (picture 28): a frame and a ##nom## text, six lines of data with their
/// column names, two columns: six copies, each text filled from its line.
#[test]
fn copy_with_variables_fills_texts_from_each_line_of_data() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let frame =
        h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([2.0, 2.0], 1.5, 1.5, 0.0))], Prim::Free);
    let text = Prim::Text { at: [1.4, 1.4], height: 0.3, text: "##nom##".into(), style: Default::default() };
    let words = h.state_mut().work.doc.add_vector(text.paths(), text);
    for group in [false, true] {
        h.state_mut().work.selection.shapes = vec![frame, words];
        if group {
            h.state_mut().group_selected();
        }
        h.state_mut().open_var_copy();
        let mut f = h.state().shape_windows.var_copy.clone().unwrap();
        (f.copies.cols, f.copies.data, f.copies.titles) =
            (2, "nom;ville\noak;north\noak2;north2\noak;no2\noak23;north23\noak4;north5\noak25;north264".into(), true);
        let before = h.state().work.doc.vectors.len();
        let made = h.state_mut().make_var_copies(&f).unwrap();
        assert_eq!(made, 6, "one copy per line of data");
        let texts: Vec<String> = h.state().work.doc.vectors[before..]
            .iter()
            .flat_map(|v| {
                let mut out = Vec::new();
                v.each(&mut |m: &crate::project::Vector| {
                    if let Prim::Text { text, .. } = &m.prim {
                        out.push(text.clone())
                    }
                });
                out
            })
            .collect();
        assert_eq!(texts, ["oak", "oak2", "oak", "oak23", "oak4", "oak25"], "grouped: {group}");
        h.state_mut().do_undo();
        if group {
            h.state_mut().do_undo();
        }
    }
}
