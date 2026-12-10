//! Sheets, layers, nesting and copies.

use super::*;

#[test]
fn a_piece_leaves_every_shape_on_its_own_layer() {
    let mut h = job_with_square([3.0, 3.0]);
    let outline = h.state().doc.vectors[0].id;
    h.state_mut().doc.layers.push(crate::ui::app::Layer::named("Holes"));
    h.state_mut().doc.layers.push(crate::ui::app::Layer::named("Third"));
    h.state_mut().doc.active_layer = 1;
    let c = [3.0, 3.0];
    let hole = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle(c, 0.25))], Prim::Circle { c, r: 0.25 });
    h.state_mut().doc.active_layer = 2;
    let layer = |h: &Harness<'static, App>, id: u64| h.state().doc.vectors.iter().find(|v| v.id == id).unwrap().layer;
    let (first, second) = (layer(&h, outline), layer(&h, hole));
    assert_ne!(first, second);
    h.state_mut().selected = vec![outline, hole];
    h.run();
    click(&mut h, "Make Piece");
    assert_eq!((layer(&h, outline), layer(&h, hole)), (first, second), "made directly");
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert_eq!((layer(&h, outline), layer(&h, hole)), (first, second), "after moving");
    click(&mut h, "Release Piece");
    assert_eq!((layer(&h, outline), layer(&h, hole)), (first, second), "after releasing");
    // A simple group holds them on one layer for now, but a piece made from it gives them back.
    h.state_mut().selected = vec![outline, hole];
    h.run();
    click(&mut h, "Group");
    assert_eq!(h.state().doc.vectors[0].layer, 2, "the active one, as they had none in common");
    click(&mut h, "Make Piece");
    assert_eq!((layer(&h, outline), layer(&h, hole)), (first, second), "made from a group");
}

#[test]
fn nesting_and_spacing_count_a_piece_once() {
    let (mut h, outline, hole, beside) = sheet_with_a_piece();
    let apart = left_of(&h, hole) - left_of(&h, outline);
    h.state_mut().selected = vec![outline, hole, beside];
    h.state_mut().start_xform(Xform::Nest);
    h.state_mut().apply_xform();
    h.run();
    assert!((left_of(&h, hole) - left_of(&h, outline) - apart).abs() < 1e-9, "a piece isn't pulled apart");
    assert!(h.state().status.contains('2'), "two parts: {}", h.state().status);
    // Three holes of one piece are spaced inside it.
    let (mut h, outline, hole, _) = sheet_with_a_piece();
    let add = |h: &mut Harness<'static, App>, x: f64| {
        let c = [x, 3.0];
        let id = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle(c, 0.1))], Prim::Circle { c, r: 0.1 });
        let piece = h.state().doc.vectors.iter().find(|v| v.id == outline).unwrap().piece;
        h.state_mut().doc.put_in_piece(&[id], piece);
        id
    };
    let (two, three) = (add(&mut h, 3.2), add(&mut h, 3.8));
    let before = box_of(&h, outline);
    h.state_mut().selected = vec![hole, two, three];
    h.state_mut().space_selection(true);
    h.run();
    assert_eq!(box_of(&h, outline), before, "the outline wasn't selected");
    let middle = |h: &Harness<'static, App>, id: u64| {
        let (a, b) = box_of(h, id);
        (a[0] + b[0]) / 2.0
    };
    assert!((middle(&h, two) - (middle(&h, hole) + middle(&h, three)) / 2.0).abs() < 1e-6);
}

#[test]
fn a_depth_typed_as_a_sum_follows_the_document_variables() {
    let mut h = job_with_square([4.0, 4.0]);
    h.state_mut().doc.variables = vec![crate::formula::Variable { name: "depth".into(), value: 0.4 }];
    h.state_mut().start_op(crate::cam::toolpath::OpKind::Profile);
    if let RightMode::Op { op, .. } = &mut h.state_mut().right {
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
    let RightMode::Op { op, .. } = &h.state().right else { panic!("the toolpath form is open") };
    assert!((op.cut_depth - 0.2).abs() < 1e-9, "worked out: {}", op.cut_depth);
    assert_eq!(op.formulas.cut_depth, "{depth}/2", "the sum is kept");
    h.state_mut().calculate_op();
    h.run();
    let behind = h.state_mut().set_variables(vec![crate::formula::Variable { name: "depth".into(), value: 0.6 }]).unwrap();
    assert_eq!(behind.len(), 1, "the toolpath using it needs recalculating");
    assert!((h.state().doc.toolpaths[0].op.cut_depth - 0.3).abs() < 1e-9);
    let broken = h.state_mut().set_variables(Vec::new());
    assert!(broken.is_err(), "a sum would lose its variable");
    assert_eq!(h.state().doc.variables.len(), 1, "nothing changed then");
}

/// Several sheets: each has its own shapes and toolpaths, only the one showing is seen and cut,
/// shapes can be sent to another, and deleting a sheet takes its shapes with it.
#[test]
fn sheets_keep_their_own_shapes_and_toolpaths() {
    let mut h = job_with_square([5.0, 5.0]);
    let first = h.state().doc.vectors[0].id;
    assert_eq!(h.state().doc.sheet_count(), 1);
    h.state_mut().add_sheet();
    assert_eq!((h.state().doc.sheet_count(), h.state().doc.active_sheet), (2, 1));
    let doc = &h.state().doc;
    assert!(!doc.shows(&doc.vectors[0]), "the first sheet's square is not on the second");
    let second = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([3.0, 3.0], 1.0, 1.0, 0.0))], Prim::Free);
    let on = |h: &Harness<'static, App>, id: u64| h.state().doc.vectors.iter().find(|v| v.id == id).map(|v| v.sheet);
    assert_eq!(on(&h, second), Some(1));
    // A toolpath made now belongs to this sheet.
    h.state_mut().doc.toolpaths.push(crate::ui::app::Toolpath {
        group: None,
        op: crate::cam::toolpath::blank_op(
            crate::cam::toolpath::OpKind::Profile,
            "p".into(),
            crate::cam::toolpath::default_tools()[0].clone(),
            0.1,
            Vec::new(),
        ),
        visible: true,
        color: [0, 0, 0],
        moves: Default::default(),
        kept_moves: None,
        kept_steps: None,
        face: 0,
        sheet: 1,
    });
    assert!(h.state().doc.toolpath_on_side(&h.state().doc.toolpaths[0]));
    h.state_mut().show_sheet(0);
    assert!(!h.state().doc.toolpath_on_side(&h.state().doc.toolpaths[0]));
    // Send the square to sheet 2, then delete sheet 2: both shapes and the toolpath go.
    h.state_mut().selected = vec![first];
    h.state_mut().move_selected_to_sheet(1);
    assert_eq!(on(&h, first), Some(1));
    h.state_mut().show_sheet(1);
    h.state_mut().delete_sheet();
    assert_eq!(h.state().doc.sheet_count(), 1);
    assert!(h.state().doc.vectors.is_empty() && h.state().doc.toolpaths.is_empty());
    h.state_mut().do_undo();
    assert_eq!((h.state().doc.sheet_count(), h.state().doc.vectors.len()), (2, 2));
}

/// Nesting more parts than fit on the sheet puts the rest on new sheets after the others, laid
/// out the same way.
#[test]
fn nesting_more_than_fits_adds_sheets() {
    let mut h = harness();
    h.state_mut().new_file();
    let mut ids = Vec::new();
    // Twelve 3 inch squares on a 10 inch sheet: nine fit at most.
    for k in 0..12 {
        let c = [1.0 + (k % 4) as f64 * 0.5, 1.0 + (k / 4) as f64 * 0.5];
        ids.push(h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect(c, 3.0, 3.0, 0.0))], Prim::Free));
    }
    h.state_mut().selected = ids.clone();
    h.state_mut().start_xform(Xform::Nest);
    h.state_mut().apply_xform();
    h.run();
    let doc = &h.state().doc;
    assert!(doc.sheet_count() >= 2, "{}", h.state().status);
    let on_second = doc.vectors.iter().filter(|v| v.sheet == 1).count();
    assert!(on_second > 0 && on_second < 12);
    assert!(h.state().status.contains("sheets"), "{}", h.state().status);
    // Every part sits inside the sheet, whichever it is on.
    for v in &doc.vectors {
        let (lo, hi) = crate::geom::bbox(&v.paths).unwrap();
        assert!(lo[0] >= -1e-9 && lo[1] >= -1e-9 && hi[0] <= 10.0 + 1e-9 && hi[1] <= 10.0 + 1e-9, "{lo:?} {hi:?}");
    }
}

/// With rotation allowed, nesting turns parts too tall for the sheet to lie along the rows, so
/// they fit; without it they run past the sheet.
#[test]
fn nesting_may_turn_parts() {
    let make = |h: &mut Harness<'static, App>| {
        h.state_mut().new_file();
        h.state_mut().doc.job.height = 5.0;
        let ids: Vec<u64> = (0..3)
            .map(|k| {
                h.state_mut()
                    .doc
                    .add_vector(vec![crate::geom::Path::closed(crate::geom::rect([2.0 + k as f64 * 1.5, 2.5], 1.0, 6.0, 0.0))], Prim::Free)
            })
            .collect();
        h.state_mut().selected = ids;
        h.state_mut().start_xform(Xform::Nest);
    };
    let inside = |h: &Harness<'static, App>| {
        h.state().doc.vectors.iter().all(|v| {
            let (lo, hi) = crate::geom::bbox(&v.paths).unwrap();
            lo[0] >= -1e-9 && hi[0] <= 10.0 + 1e-9 && lo[1] >= -1e-9 && hi[1] <= 5.0 + 1e-9
        })
    };
    let mut h = harness();
    make(&mut h);
    if let crate::ui::app::LeftForm::Xform(f) = &mut h.state_mut().left {
        assert!(f.nest_turn && f.part_in_part && f.nest_step == 45.0, "the starting values");
        f.nest_turn = false;
    }
    h.state_mut().apply_xform();
    assert!(!inside(&h), "upright they run past the sheet");
    make(&mut h);
    if let crate::ui::app::LeftForm::Xform(f) = &mut h.state_mut().left {
        f.nest_turn = true;
    }
    h.state_mut().apply_xform();
    h.run();
    assert!(inside(&h), "{}", h.state().status);
    assert_eq!(h.state().doc.sheet_count(), 1);
    for v in &h.state().doc.vectors {
        let (lo, hi) = crate::geom::bbox(&v.paths).unwrap();
        assert!(hi[0] - lo[0] > hi[1] - lo[1], "lying along X: {lo:?} {hi:?}");
    }
}

/// A negative border, clearance or tool size counts as 0 when nesting.
#[test]
fn nesting_settings_below_zero_count_as_zero() {
    assert_eq!(crate::ui::drawing::nesting::nest_value(-2.0), 0.0);
    assert_eq!(crate::ui::drawing::nesting::nest_value(0.3), 0.3);
    let mut h = harness();
    h.state_mut().new_file();
    let id = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([5.0, 5.0], 2.0, 2.0, 0.0))], Prim::Free);
    h.state_mut().selected = vec![id];
    h.state_mut().start_xform(Xform::Nest);
    if let crate::ui::app::LeftForm::Xform(f) = &mut h.state_mut().left {
        f.border = -1.0;
    }
    h.state_mut().apply_xform();
    let (lo, _) = crate::geom::bbox(&h.state().doc.vectors[0].paths).unwrap();
    assert!(lo[0].abs() < 1e-9 && lo[1].abs() < 1e-9, "from the corner itself: {lo:?}");
}

/// Part in part: small parts land in the hole of a frame and move with it.
#[test]
fn nesting_puts_small_parts_in_holes() {
    let mut h = harness();
    h.state_mut().new_file();
    let frame = h.state_mut().doc.add_vector(
        vec![
            crate::geom::Path::closed(crate::geom::rect([5.0, 5.0], 6.0, 6.0, 0.0)),
            crate::geom::Path::closed(crate::geom::rect([5.0, 5.0], 4.0, 4.0, 0.0)),
        ],
        Prim::Free,
    );
    let smalls: Vec<u64> = (0..3)
        .map(|k| {
            h.state_mut()
                .doc
                .add_vector(vec![crate::geom::Path::closed(crate::geom::rect([1.0 + k as f64 * 1.5, 9.0], 1.0, 1.0, 0.0))], Prim::Free)
        })
        .collect();
    let mut all = vec![frame];
    all.extend(&smalls);
    h.state_mut().selected = all;
    h.state_mut().start_xform(Xform::Nest);
    if let crate::ui::app::LeftForm::Xform(f) = &mut h.state_mut().left {
        f.part_in_part = true;
    }
    h.state_mut().apply_xform();
    h.run();
    let doc = &h.state().doc;
    let fr = doc.vectors.iter().find(|v| v.id == frame).unwrap();
    let (flo, fhi) = crate::geom::bbox(&fr.paths[1..]).unwrap();
    for id in &smalls {
        let v = doc.vectors.iter().find(|v| v.id == *id).unwrap();
        let (lo, hi) = crate::geom::bbox(&v.paths).unwrap();
        assert!(lo[0] >= flo[0] && lo[1] >= flo[1] && hi[0] <= fhi[0] && hi[1] <= fhi[1], "in the hole: {lo:?} {hi:?} vs {flo:?} {fhi:?}");
    }
    // Apart from each other.
    let boxes: Vec<_> =
        smalls.iter().map(|id| crate::geom::bbox(&doc.vectors.iter().find(|v| v.id == *id).unwrap().paths).unwrap()).collect();
    for i in 0..3 {
        for j in i + 1..3 {
            let (a, b) = (boxes[i], boxes[j]);
            assert!(a.1[0] <= b.0[0] || b.1[0] <= a.0[0] || a.1[1] <= b.0[1] || b.1[1] <= a.0[1], "overlap");
        }
    }
    assert!(h.state().status.contains('4'), "{}", h.state().status);
}

/// "Last vector is nest boundary": the parts go inside the last shape chosen, which stays put.
#[test]
fn nesting_fills_a_chosen_outline() {
    let mut h = harness();
    h.state_mut().new_file();
    let parts: Vec<u64> = (0..6)
        .map(|k| {
            h.state_mut()
                .doc
                .add_vector(vec![crate::geom::Path::closed(crate::geom::rect([1.0 + k as f64 * 1.4, 9.3], 1.0, 1.0, 0.0))], Prim::Free)
        })
        .collect();
    let circle = crate::geom::circle([5.0, 4.5], 3.5);
    let ring = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(circle.clone())], Prim::Free);
    let mut chosen = parts.clone();
    chosen.push(ring);
    h.state_mut().selected = chosen;
    h.state_mut().start_xform(Xform::Nest);
    if let crate::ui::app::LeftForm::Xform(f) = &mut h.state_mut().left {
        f.into_boundary = true;
    }
    h.state_mut().apply_xform();
    h.run();
    let doc = &h.state().doc;
    assert_eq!(doc.vectors.iter().find(|v| v.id == ring).unwrap().paths[0].pts, circle, "the outline stays put");
    for id in &parts {
        let (lo, hi) = crate::geom::bbox(&doc.vectors.iter().find(|v| v.id == *id).unwrap().paths).unwrap();
        for c in [lo, hi, [lo[0], hi[1]], [hi[0], lo[1]]] {
            assert!((c[0] - 5.0).hypot(c[1] - 4.5) <= 3.5, "inside the circle: {c:?}");
        }
    }
    assert!(h.state().status.contains("outline"), "{}", h.state().status);
}

/// A turn step of 0 means no turning: such a part gets a full turn.
#[test]
fn a_zero_turn_step_means_no_turning() {
    let mut h = harness();
    h.state_mut().new_file();
    h.state_mut().doc.job.height = 5.0;
    let id = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([3.0, 2.5], 1.0, 6.0, 0.0))], Prim::Free);
    h.state_mut().selected = vec![id];
    h.state_mut().start_xform(Xform::Nest);
    if let crate::ui::app::LeftForm::Xform(f) = &mut h.state_mut().left {
        f.nest_turn = true;
        f.nest_step = 0.0;
    }
    h.state_mut().apply_xform();
    let (lo, hi) = crate::geom::bbox(&h.state().doc.vectors[0].paths).unwrap();
    assert!(hi[1] - lo[1] > hi[0] - lo[0], "still upright: {lo:?} {hi:?}");
}

/// Nesting by true shape: right triangles turn to fit into each other, so six fit on one sheet
/// where their boxes need two, and no two come closer than the tool's gap.
#[test]
fn nesting_by_shape_fits_triangles_together() {
    let make = |h: &mut Harness<'static, App>, by_shape: bool| {
        h.state_mut().new_file();
        let ids: Vec<u64> = (0..6)
            .map(|k| {
                let (x, y) = (0.5 + k as f64 * 1.5, 9.0);
                h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(vec![[x, y - 4.0], [x + 4.0, y - 4.0], [x, y]])], Prim::Free)
            })
            .collect();
        h.state_mut().selected = ids;
        h.state_mut().start_xform(Xform::Nest);
        if let crate::ui::app::LeftForm::Xform(f) = &mut h.state_mut().left {
            f.by_shape = by_shape;
            f.nest_turn = true;
        }
        h.state_mut().apply_xform();
    };
    let mut h = harness();
    make(&mut h, false);
    assert!(h.state().doc.sheet_count() > 1, "by their boxes they need two sheets");
    make(&mut h, true);
    let doc = &h.state().doc;
    assert_eq!(doc.sheet_count(), 1, "{}", h.state().status);
    let shapes: Vec<&crate::geom::Path> = doc.vectors.iter().map(|v| &v.paths[0]).collect();
    let near = |p: [f64; 2], path: &crate::geom::Path| {
        path.segments()
            .map(|(a, b)| {
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
                (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
            })
            .fold(f64::MAX, f64::min)
    };
    for i in 0..shapes.len() {
        let (lo, hi) = crate::geom::bbox(std::slice::from_ref(shapes[i])).unwrap();
        assert!(
            lo[0] >= 0.25 - 1e-6 && lo[1] >= 0.25 - 1e-6 && hi[0] <= 9.75 + 1e-6 && hi[1] <= 9.75 + 1e-6,
            "inside the border: {lo:?} {hi:?}"
        );
        for j in 0..shapes.len() {
            if i != j {
                let d = shapes[i].pts.iter().map(|p| near(*p, shapes[j])).fold(f64::MAX, f64::min);
                assert!(d >= 0.25 - 1e-6, "parts {i} and {j} are {d} apart");
                assert!(!crate::geom::inside_even_odd(std::iter::once(shapes[j]), shapes[i].pts[0]));
            }
        }
    }
}

/// Only closed outlines are nested; an open line stays where it is, and with nothing closed a
/// message says so.
#[test]
fn nesting_leaves_open_lines_alone() {
    let mut h = harness();
    h.state_mut().new_file();
    let line = h.state_mut().doc.add_vector(vec![crate::geom::Path::open(vec![[6.0, 6.0], [8.0, 7.0]])], Prim::Free);
    h.state_mut().selected = vec![line];
    h.state_mut().start_xform(Xform::Nest);
    h.state_mut().apply_xform();
    assert!(h.state().status.contains("No suitable parts"), "{}", h.state().status);
    let square = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([5.0, 5.0], 1.0, 1.0, 0.0))], Prim::Free);
    h.state_mut().selected = vec![line, square];
    h.state_mut().start_xform(Xform::Nest);
    h.state_mut().apply_xform();
    let doc = &h.state().doc;
    assert_eq!(doc.vectors.iter().find(|v| v.id == line).unwrap().paths[0].pts[0], [6.0, 6.0], "the line didn't move");
    let (lo, _) = crate::geom::bbox(&doc.vectors.iter().find(|v| v.id == square).unwrap().paths).unwrap();
    assert!(lo[0] < 1.0 && lo[1] < 1.0, "the square was nested: {lo:?}");
}

/// Copies per part: a square asked for three times is nested three times; nesting into an outline
/// with an open line is refused.
#[test]
fn nesting_makes_the_copies_each_part_asks_for() {
    let mut h = harness();
    h.state_mut().new_file();
    let square = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([5.0, 5.0], 2.0, 2.0, 0.0))], Prim::Free);
    h.state_mut().doc.nest_copies.insert(square, 3);
    h.state_mut().selected = vec![square];
    h.state_mut().start_xform(Xform::Nest);
    h.state_mut().apply_xform();
    let doc = &h.state().doc;
    assert_eq!(doc.vectors.len(), 3, "{}", h.state().status);
    assert!(doc.nest_copies.is_empty(), "the count goes back to one");
    let boxes: Vec<_> = doc.vectors.iter().map(|v| crate::geom::bbox(&v.paths).unwrap()).collect();
    for i in 0..3 {
        for j in i + 1..3 {
            let (a, b) = (boxes[i], boxes[j]);
            assert!(a.1[0] <= b.0[0] || b.1[0] <= a.0[0] || a.1[1] <= b.0[1] || b.1[1] <= a.0[1], "copies overlap");
        }
    }
    // An outline with an open line in it: refused.
    let open_outline = h.state_mut().doc.add_vector(
        vec![
            crate::geom::Path::closed(crate::geom::rect([5.0, 5.0], 8.0, 8.0, 0.0)),
            crate::geom::Path::open(vec![[1.0, 1.0], [2.0, 2.0]]),
        ],
        Prim::Free,
    );
    h.state_mut().selected = vec![square, open_outline];
    h.state_mut().start_xform(Xform::Nest);
    if let crate::ui::app::LeftForm::Xform(f) = &mut h.state_mut().left {
        f.into_boundary = true;
    }
    h.state_mut().apply_xform();
    assert!(h.state().status.contains("open lines"), "{}", h.state().status);
}

/// The copies box shows the count the chosen shapes share, and stays empty when they differ.
#[test]
fn the_copies_box_shows_a_shared_count_or_nothing() {
    let mut h = harness();
    h.state_mut().new_file();
    let a = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([3.0, 3.0], 1.0, 1.0, 0.0))], Prim::Free);
    let b = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([6.0, 6.0], 1.0, 1.0, 0.0))], Prim::Free);
    h.state_mut().doc.nest_copies.insert(a, 7);
    h.state_mut().doc.nest_copies.insert(b, 9);
    h.state_mut().selected = vec![a, b];
    h.state_mut().start_xform(Xform::Nest);
    h.run();
    let values =
        |h: &Harness<'static, App>| h.get_all_by_role(egui::accesskit::Role::TextInput).filter_map(|n| n.value()).collect::<Vec<String>>();
    let shown = values(&h);
    assert!(!shown.iter().any(|v| v == "7" || v == "9"), "{shown:?}");
    h.state_mut().doc.nest_copies.insert(b, 7);
    h.run();
    assert!(values(&h).iter().any(|v| v == "7"), "{:?}", values(&h));
}

/// Copies in a grid can go left and down.
#[test]
fn grid_copies_go_the_way_asked() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().start_xform(Xform::BlockCopy);
    if let LeftForm::Xform(f) = &mut h.state_mut().left {
        (f.rows, f.cols, f.dx, f.dy, f.use_offset, f.copy_left, f.copy_down) = (2, 2, 1.0, 1.0, false, true, true);
    }
    h.run();
    h.state_mut().apply_xform();
    let lows: Vec<[f64; 2]> = h.state().doc.vectors.iter().map(|v| crate::geom::bbox(&v.paths).unwrap().0).collect();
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
    a.doc.job.units = crate::ui::app::Units::Mm;
    (a.doc.job.width, a.doc.job.height) = (400.0, 400.0);
    let frame = a.doc.add_vector(
        vec![crate::geom::Path::closed(crate::geom::rect([60.0, 50.0], 114.0, 98.0, 0.0))],
        Prim::Rect { c: [60.0, 50.0], w: 114.0, h: 98.0, corner: 0.0 },
    );
    let prim = Prim::Text { at: [20.0, 40.0], height: 20.0, text: "Name".into(), style: Default::default() };
    let text = a.doc.add_vector(prim.paths(), prim);
    a.selected = vec![frame, text];
    a.open_plates();
    let mut f = a.plates.take().unwrap();
    f.data = "Anna\nBob\nChloé\n".into();
    f.margins = [10.0; 4];
    f.gaps = [5.0, 5.0];
    f.texts[0].2 = crate::ui::drawing::plates::Fill::Column(0);
    a.make_plates(&f);
    h.run();
    let a = h.state();
    let texts: Vec<String> = a
        .doc
        .vectors
        .iter()
        .filter_map(|v| match &v.prim {
            Prim::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(texts, ["Anna", "Bob", "Chloé"]);
    assert_eq!(a.doc.vectors.len(), 6, "three plates of two shapes");
    let boxes: Vec<([f64; 2], [f64; 2])> =
        a.doc.vectors.iter().filter(|v| matches!(v.prim, Prim::Rect { .. })).map(|v| crate::geom::bbox(&v.paths).unwrap()).collect();
    assert!((boxes[0].0[0] - 10.0).abs() < 1e-6 && (boxes[0].1[1] - 390.0).abs() < 1e-6, "the first at the top left: {:?}", boxes[0]);
    assert!((boxes[1].0[0] - 129.0).abs() < 1e-6, "the next to its right: {:?}", boxes[1]);
}

/// The person's request: each sheet has its own material and origin, all sheets show side by side
/// (the others greyed, with their shapes and toolpaths), and a click on a greyed one works on it.
#[test]
fn each_sheet_has_its_own_material_and_they_lie_side_by_side() {
    let mut h = job_with_square([5.0, 5.0]);
    let (w0, t0) = (h.state().doc.job.width, h.state().doc.job.thickness);
    h.state_mut().add_sheet();
    // A new sheet starts as the one it was added from, then gets its own board and zero.
    assert_eq!(h.state().doc.job.width, w0);
    h.state_mut().doc.job.width = w0 / 2.0;
    h.state_mut().doc.job.thickness = t0 / 4.0;
    h.state_mut().doc.job.datum = crate::ui::app::Datum::Centre;
    h.state_mut().show_sheet(0);
    assert_eq!((h.state().doc.job.width, h.state().doc.job.thickness), (w0, t0), "the first sheet's own board");
    assert_ne!(h.state().doc.job.datum, crate::ui::app::Datum::Centre);
    assert_eq!(h.state().doc.sheet_job(1).width, w0 / 2.0);
    assert!(!h.state().doc.same_material(1));
    // Saved and read back, each sheet keeps its own.
    let text = serde_json::to_string(&h.state().doc).unwrap();
    let back: crate::ui::app::Doc = serde_json::from_str(&text).unwrap();
    assert_eq!((back.job.width, back.sheet_job(1).width, back.sheet_job(1).thickness), (w0, w0 / 2.0, t0 / 4.0));
    // Changing the units changes every sheet's.
    let other =
        if h.state().doc.job.units == crate::ui::app::Units::Mm { crate::ui::app::Units::Inches } else { crate::ui::app::Units::Mm };
    h.state_mut().doc.set_units(other);
    let k = h.state().doc.job.width / w0;
    assert!((h.state().doc.sheet_job(1).width - w0 / 2.0 * k).abs() < 1e-9);
    let other =
        if h.state().doc.job.units == crate::ui::app::Units::Mm { crate::ui::app::Units::Inches } else { crate::ui::app::Units::Mm };
    h.state_mut().doc.set_units(other);
    // The view takes in both sheets, the second to the right of the first.
    let view = h.state().view2d.rect;
    h.state_mut().fit_view(view);
    h.run();
    let (a, b) = (h.state().sheet_rect(0), h.state().sheet_rect(1));
    assert!(b.left() > a.right() && (b.bottom() - a.bottom()).abs() < 0.5, "{a:?} {b:?}");
    let view = h.state().view2d.rect;
    assert!(view.contains_rect(a) && view.contains_rect(b), "{view:?} {a:?} {b:?}");
    // A click on the greyed sheet works on it, where it was drawn.
    let at = b.center();
    let was = b;
    click_at(&mut h, at);
    assert_eq!(h.state().doc.active_sheet, 1);
    assert_eq!(h.state().doc.job.width, w0 / 2.0);
    let now = h.state().sheet_rect(1);
    assert!((now.left() - was.left()).abs() < 0.5 && (now.top() - was.top()).abs() < 0.5, "it stays put: {was:?} {now:?}");
    assert!(h.state().sheet_at(h.state().sheet_rect(0).center()) == Some(0));
    // Deleting it brings back the first sheet's board.
    h.state_mut().delete_sheet();
    assert_eq!(h.state().doc.job.width, w0);
}

/// The person's request: the document's variables open from an icon in the Draw panel.
#[test]
fn the_document_variables_open_from_the_draw_panel() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().left_tab = crate::ui::app::LeftTab::Drawing;
    h.run();
    click(&mut h, "Document Variables...");
    assert!(h.state().variables_form.is_some());
}

/// The person's request, continued: the sheets have tabs along the bottom of the view; a tab
/// shows its sheet, and a sheet can be renamed and duplicated with its shapes and toolpaths.
#[test]
fn sheet_tabs_rename_and_duplicate() {
    let mut h = job_with_square([5.0, 5.0]);
    let square = h.state().doc.vectors[0].id;
    let mut op = crate::cam::toolpath::blank_op(
        crate::cam::toolpath::OpKind::Profile,
        "Outline".into(),
        crate::cam::toolpath::default_tools()[0].clone(),
        0.5,
        Vec::new(),
    );
    op.source = vec![square];
    h.state_mut().doc.toolpaths.push(crate::ui::app::Toolpath {
        group: Some("Cuts".into()),
        op,
        visible: true,
        color: [0, 0, 0],
        moves: Default::default(),
        kept_moves: None,
        kept_steps: None,
        face: 0,
        sheet: 0,
    });
    h.state_mut().doc.job.thickness = 12.0;
    h.run();
    // One sheet: its tab, and + to add one.
    h.get_by_label("Sheet 1");
    click(&mut h, "Add a sheet of the job's size");
    assert_eq!(h.state().doc.active_sheet, 1);
    click(&mut h, "Sheet 1");
    assert_eq!(h.state().doc.active_sheet, 0);
    h.state_mut().rename_sheet(0, "Oak");
    h.run();
    h.get_by_label("Oak");
    assert_eq!(h.state().doc.sheet_name(1), "Sheet 2");
    // Duplicated: a third sheet with the same board, a copy of the square and of its toolpath,
    // which works on the copy.
    h.state_mut().duplicate_sheet(0);
    let doc = &h.state().doc;
    assert_eq!((doc.sheet_count(), doc.active_sheet), (3, 2));
    assert_eq!(doc.sheet_name(2), "Oak (copy)");
    assert_eq!(doc.job.thickness, 12.0);
    let copy = doc.vectors.iter().find(|v| v.sheet == 2).expect("the square copied");
    assert_ne!(copy.id, square);
    let tp = doc.toolpaths.iter().find(|t| t.sheet == 2).expect("the toolpath copied");
    assert_eq!(tp.op.source, vec![copy.id]);
    assert_eq!(tp.group.as_deref(), Some("Cuts"));
    assert_eq!(doc.toolpaths.iter().filter(|t| t.sheet == 0).count(), 1, "the first sheet keeps its own");
    // Deleting the middle sheet keeps the names of the others with their sheets.
    h.state_mut().show_sheet(1);
    h.state_mut().delete_sheet();
    assert_eq!((h.state().doc.sheet_name(0), h.state().doc.sheet_name(1)), ("Oak".to_string(), "Oak (copy)".to_string()));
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
    let mut f = crate::ui::app::DrawForm::new(crate::ui::app::DrawKind::Rect, &h.state().doc.job);
    f.w = 3.0;
    f.h = 1.5;
    f.anchor = crate::ui::app::Datum::BottomLeft;
    f.c = [2.5, 2.75];
    f.formulas.insert("w".into(), "{len}".into());
    f.formulas.insert("h".into(), "{len}/2".into());
    f.formulas.insert("x".into(), "1".into());
    h.state_mut().left = LeftForm::Draw(f);
    h.state_mut().apply_draw();
    let rect = h.state().doc.vectors[0].id;
    // A toolpath cuts it.
    let mut op = crate::cam::toolpath::blank_op(
        crate::cam::toolpath::OpKind::Profile,
        "Outline".into(),
        crate::cam::toolpath::default_tools()[0].clone(),
        0.1,
        Vec::new(),
    );
    op.source = vec![rect];
    h.state_mut().doc.toolpaths.push(crate::ui::app::Toolpath {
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
    let line = h.state_mut().doc.add_vector(vec![crate::geom::Path::open(vec![[2.0, 8.0], [6.0, 8.0]])], Prim::Free);
    use crate::ui::drawing::constraints::{DimMode, Elem};
    assert!(h.state_mut().make_dimension(&[Elem::Seg { v: line, path: 0, seg: 0 }], DimMode::Smart));
    h.run();
    h.state_mut().dim.text = "{len}*2".into();
    h.run();
    click(&mut h, "Set Value");
    assert_eq!(h.state().doc.constraints[0].formula, "{len}*2");
    let length = |h: &Harness<'static, App>| {
        let v = h.state().doc.vectors.iter().find(|v| v.id == line).unwrap();
        let (a, b) = (v.paths[0].pts[0], v.paths[0].pts[1]);
        (b[0] - a[0]).hypot(b[1] - a[1])
    };
    assert!((length(&h) - 6.0).abs() < 1e-6, "{}", length(&h));
    // len becomes 4: the rectangle is 4 by 2, its corner still at x = 1; the line 8 long.
    let behind = h.state_mut().set_variables(vec![crate::formula::Variable { name: "len".into(), value: 4.0 }]).unwrap();
    let (lo, hi) = crate::geom::bbox(&h.state().doc.vectors.iter().find(|v| v.id == rect).unwrap().paths).unwrap();
    assert!((hi[0] - lo[0] - 4.0).abs() < 1e-9 && (hi[1] - lo[1] - 2.0).abs() < 1e-9, "{lo:?} {hi:?}");
    let zero = h.state().doc.job.origin();
    assert!((lo[0] - zero[0] - 1.0).abs() < 1e-9, "{lo:?}");
    assert!((length(&h) - 8.0).abs() < 1e-6, "{}", length(&h));
    assert_eq!(behind, ["Outline"], "the toolpath on the rectangle is to be recalculated");
    // Opened again, the form shows the sums.
    h.state_mut().selected = vec![rect];
    h.state_mut().start_draw(crate::ui::app::DrawKind::Rect);
    match &h.state().left {
        LeftForm::Draw(f) => assert_eq!(f.formulas.get("w").map(String::as_str), Some("{len}")),
        _ => panic!("the rectangle's form"),
    }
    // A value the sums can't take leaves everything as it was.
    let err = h.state_mut().set_variables(vec![]);
    assert!(err.is_err());
    assert_eq!(h.state().doc.variables.len(), 1);
}

/// The person's report: a square with a circle whose diameter is a dimension typed with a variable
/// didn't change in the copies. The rules go with each copy and take the copy's value.
#[test]
fn copies_with_variables_follow_a_dimension_typed_with_a_variable() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let square =
        h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([20.0, 20.0], 30.0, 30.0, 0.0))], Prim::Free);
    let circle = Prim::Circle { c: [20.0, 20.0], r: 5.0 };
    let round = h.state_mut().doc.add_vector(circle.paths(), circle);
    h.run();
    // Its diameter dimensioned as {d}: the variable is made with the diameter it has (10).
    use crate::ui::drawing::constraints::{DimMode, Elem};
    assert!(h.state_mut().make_dimension(&[Elem::Round { v: round }], DimMode::Smart));
    h.run();
    h.state_mut().dim.text = "{d}".into();
    h.run();
    click(&mut h, "Set Value");
    assert_eq!(h.state().doc.variables.iter().find(|v| v.name == "d").map(|v| v.value), Some(10.0));
    // Two copies with d stepping by 5.
    h.state_mut().selected = vec![square, round];
    h.state_mut().open_var_copy();
    {
        let f = h.state_mut().var_copy.as_mut().unwrap();
        f.steps = vec![("d".into(), 5.0)];
        // Three columns on one line: the square and circle, then two copies beside them.
        (f.cols, f.rows, f.dx, f.dy, f.use_offset) = (3, 1, 50.0, 50.0, true);
    }
    h.run();
    click(&mut h, "Make the copies");
    assert!(h.state().var_copy.is_none(), "{:?}", h.state().var_copy.as_ref().and_then(|f| f.problem.clone()));
    let diameters: Vec<f64> = h
        .state()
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
    assert!(h.state().doc.constraints.iter().filter(|c| !c.formula.is_empty()).count() == 1);
}

/// The person's request: Copy with Variables takes the settings of Copies in a grid: the way the
/// columns and rows go, the shift of each row or column, and grouping.
#[test]
fn copies_with_variables_go_the_way_asked_and_can_be_grouped() {
    let mut h = job_with_square([5.0, 5.0]);
    let id = h.state().doc.vectors[0].id;
    let (lo, _) = crate::geom::bbox(&h.state().doc.vectors[0].paths).unwrap();
    h.state_mut().selected = vec![id];
    h.state_mut().open_var_copy();
    {
        let f = h.state_mut().var_copy.as_mut().unwrap();
        (f.cols, f.rows, f.dx, f.dy, f.use_offset, f.copy_left, f.copy_down, f.group) = (2, 2, 10.0, 10.0, true, true, true, true);
    }
    h.run();
    click(&mut h, "Make the copies");
    // One group: the square and its three copies, to the left and below it.
    let doc = &h.state().doc;
    assert_eq!(doc.vectors.len(), 1, "grouped");
    assert_eq!(doc.vectors[0].members.len(), 4);
    let corners: Vec<[f64; 2]> = doc.vectors[0].members.iter().map(|m| crate::geom::bbox(&m.paths).unwrap().0).collect();
    for want in [[lo[0] - 10.0, lo[1]], [lo[0], lo[1] - 10.0], [lo[0] - 10.0, lo[1] - 10.0]] {
        assert!(corners.iter().any(|c| (c[0] - want[0]).abs() < 1e-9 && (c[1] - want[1]).abs() < 1e-9), "{want:?} in {corners:?}");
    }
}

/// A toolpath moves to another sheet from its right-click menu, out of its group, and shows there.
#[test]
fn a_toolpath_moves_to_another_sheet() {
    let mut h = square_with_profile();
    h.state_mut().add_sheet();
    let other = h.state().doc.sheet_count() - 1;
    h.state_mut().doc.active_sheet = 0;
    h.state_mut().doc.toolpaths[0].group = Some("Parts".into());
    h.state_mut().move_toolpath_to_sheet(0, other);
    let t = &h.state().doc.toolpaths[0];
    assert_eq!((t.sheet as usize, t.group.clone()), (other, None));
    assert!(h.state().status.contains("moved to"), "{}", h.state().status);
    // Undo brings it back.
    h.state_mut().do_undo();
    assert_eq!(h.state().doc.toolpaths[0].sheet, 0);
}

/// The person's report (picture 28): a frame and a ##nom## text, six lines of data with their
/// column names, two columns: six copies, each text filled from its line.
#[test]
fn copy_with_variables_fills_texts_from_each_line_of_data() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let frame = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([2.0, 2.0], 1.5, 1.5, 0.0))], Prim::Free);
    let text = Prim::Text { at: [1.4, 1.4], height: 0.3, text: "##nom##".into(), style: Default::default() };
    let words = h.state_mut().doc.add_vector(text.paths(), text);
    for group in [false, true] {
        h.state_mut().selected = vec![frame, words];
        if group {
            h.state_mut().group_selected();
        }
        h.state_mut().open_var_copy();
        let mut f = h.state().var_copy.clone().unwrap();
        (f.cols, f.data, f.titles) =
            (2, "nom;ville\noak;north\noak2;north2\noak;no2\noak23;north23\noak4;north5\noak25;north264".into(), true);
        let before = h.state().doc.vectors.len();
        let made = h.state_mut().make_var_copies(&f).unwrap();
        assert_eq!(made, 6, "one copy per line of data");
        let texts: Vec<String> = h.state().doc.vectors[before..]
            .iter()
            .flat_map(|v| {
                let mut out = Vec::new();
                v.each(&mut |m: &crate::ui::app::Vector| {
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

/// A job with squares of these sizes, all chosen, about to be nested.
fn squares_to_nest(sizes: &[f64]) -> (Harness<'static, App>, Vec<u64>) {
    let mut h = harness();
    h.state_mut().new_file();
    let ids: Vec<u64> = sizes
        .iter()
        .map(|s| h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([5.0, 5.0], *s, *s, 0.0))], Prim::Free))
        .collect();
    h.state_mut().selected = ids.clone();
    h.state_mut().start_xform(Xform::Nest);
    (h, ids)
}

fn nest_form<'a>(h: &'a mut Harness<'static, App>) -> &'a mut crate::ui::app::XformForm {
    match &mut h.state_mut().left {
        LeftForm::Xform(f) => f,
        _ => panic!("no form"),
    }
}

fn none_overlap(a: &App, sheet: u8) -> usize {
    let on: Vec<_> = a.doc.vectors.iter().filter(|v| v.sheet == sheet).map(|v| crate::geom::bbox(&v.paths).unwrap()).collect();
    for i in 0..on.len() {
        for j in i + 1..on.len() {
            let (p, q) = (on[i], on[j]);
            let apart = p.1[0] <= q.0[0] || q.1[0] <= p.0[0] || p.1[1] <= q.0[1] || q.1[1] <= p.0[1];
            assert!(apart, "{p:?} {q:?}");
        }
    }
    on.len()
}

#[test]
fn nesting_fills_the_room_left_with_copies() {
    for by_shape in [false, true] {
        let (mut h, ids) = squares_to_nest(&[6.0, 1.0]);
        h.state_mut().doc.nest_fill.insert(ids[1]);
        let f = nest_form(&mut h);
        (f.by_shape, f.nest_turn) = (by_shape, false);
        h.state_mut().apply_xform();
        let n = none_overlap(h.state(), 0);
        // The sheet is 10 by 10; a square takes 1.25 with its gap, the big one 6.25.
        assert!((20..=40).contains(&n), "by shape {by_shape}: {n} on the sheet, {}", h.state().status);
        assert_eq!(h.state().doc.sheet_count(), 1);
        assert!(h.state().doc.nest_fill.is_empty(), "asked for once");
    }
    // In an outline too.
    let (mut h, ids) = squares_to_nest(&[1.0, 8.0]);
    h.state_mut().doc.nest_fill.insert(ids[0]);
    nest_form(&mut h).into_boundary = true;
    h.state_mut().apply_xform();
    h.state_mut().doc.vectors.retain(|v| v.id != ids[1]);
    let n = none_overlap(h.state(), 0);
    assert!((25..=36).contains(&n), "{n} in the outline");
}

#[test]
fn nesting_goes_on_the_sheet_chosen_and_keeps_clear_of_what_is_there() {
    use crate::ui::drawing::nesting::OnSheet;
    for by_shape in [false, true] {
        let (mut h, ids) = squares_to_nest(&[3.0, 3.0, 3.0]);
        h.state_mut().add_sheet();
        h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([2.0, 2.0], 3.0, 3.0, 0.0))], Prim::Free);
        h.state_mut().show_sheet(0);
        h.state_mut().selected = ids.clone();
        h.state_mut().start_xform(Xform::Nest);
        let f = nest_form(&mut h);
        (f.nest.sheet, f.nest.around, f.by_shape, f.nest_turn) = (OnSheet::Number(1), true, by_shape, false);
        h.state_mut().apply_xform();
        assert_eq!(none_overlap(h.state(), 1), 4, "by shape {by_shape}: {}", h.state().status);
        assert_eq!(h.state().doc.active_sheet, 1, "the sheet filled is the one shown");
        assert_eq!(h.state().selected.len(), 3);
        // On a new sheet.
        let f = crate::ui::app::XformForm {
            nest: crate::ui::drawing::nesting::Where { sheet: OnSheet::New, ..Default::default() },
            ..nest_form_like(&h)
        };
        h.state_mut().left = LeftForm::Xform(f);
        h.state_mut().apply_xform();
        assert_eq!((h.state().doc.sheet_count(), none_overlap(h.state(), 2)), (3, 3));
    }
}

fn nest_form_like(h: &Harness<'static, App>) -> crate::ui::app::XformForm {
    crate::ui::app::XformForm::new(Xform::Nest, &h.state().doc.job)
}

#[test]
fn nesting_takes_along_the_other_face_and_the_3d_shapes() {
    let (mut h, ids) = squares_to_nest(&[4.0]);
    let a = h.state_mut();
    (a.doc.job.two_sided, a.doc.job.flip_around_y) = (true, true);
    // On the other face, seen turned over: the same place mirrored.
    let back = a.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle([4.5, 5.0], 0.5))], Prim::Free);
    a.doc.vectors.last_mut().unwrap().face = 1;
    let circle = vec![crate::geom::Path::closed(crate::geom::circle([5.5, 5.0], 0.5))];
    a.doc.components.push(crate::model3d::relief::Component {
        name: "Dome".into(),
        paths: circle,
        profile: crate::model3d::relief::Profile::Flat,
        height: 0.2,
        base: 0.0,
        combine: crate::model3d::relief::Combine::Add,
        visible: true,
        surface: None,
        whole: false,
        ..Default::default()
    });
    let f = nest_form(&mut h);
    (f.nest_turn, f.border) = (false, 0.5);
    h.state_mut().apply_xform();
    let a = h.state();
    let middle = |paths: &[crate::geom::Path]| {
        let (lo, hi) = crate::geom::bbox(paths).unwrap();
        [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0]
    };
    let of = |id: u64| middle(&a.doc.vectors.iter().find(|v| v.id == id).unwrap().paths);
    let close = |p: [f64; 2], q: [f64; 2]| assert!((p[0] - q[0]).abs() < 1e-6 && (p[1] - q[1]).abs() < 1e-6, "{p:?} {q:?}");
    close(of(ids[0]), [2.5, 2.5]);
    close(middle(&a.doc.components[0].paths), [3.0, 2.5]);
    close(of(back), [7.0, 2.5]);
}
