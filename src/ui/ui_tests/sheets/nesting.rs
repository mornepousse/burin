//! Nesting parts on sheets.

use super::*;

/// A job with squares of these sizes, all chosen, about to be nested.
fn squares_to_nest(sizes: &[f64]) -> (Harness<'static, App>, Vec<u64>) {
    let mut h = harness();
    h.state_mut().new_file();
    let ids: Vec<u64> = sizes
        .iter()
        .map(|s| h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([5.0, 5.0], *s, *s, 0.0))], Prim::Free))
        .collect();
    h.state_mut().work.selection.shapes = ids.clone();
    h.state_mut().start_xform(Xform::Nest);
    (h, ids)
}

fn nest_form<'a>(h: &'a mut Harness<'static, App>) -> &'a mut crate::ui::app::XformForm {
    match &mut h.state_mut().drawing.in_hand.form {
        LeftForm::Xform(f) => f,
        _ => panic!("no form"),
    }
}

fn none_overlap(a: &App, sheet: u8) -> usize {
    let on: Vec<_> = a.work.doc.vectors.iter().filter(|v| v.sheet == sheet).map(|v| crate::geom::bbox(&v.paths).unwrap()).collect();
    for i in 0..on.len() {
        for j in i + 1..on.len() {
            let (p, q) = (on[i], on[j]);
            let apart = p.1[0] <= q.0[0] || q.1[0] <= p.0[0] || p.1[1] <= q.0[1] || q.1[1] <= p.0[1];
            assert!(apart, "{p:?} {q:?}");
        }
    }
    on.len()
}

fn nest_form_like(h: &Harness<'static, App>) -> crate::ui::app::XformForm {
    crate::ui::app::XformForm::new(Xform::Nest, &h.state().work.doc.job)
}

#[test]
fn nesting_and_spacing_count_a_piece_once() {
    let (mut h, outline, hole, beside) = sheet_with_a_piece();
    let apart = left_of(&h, hole) - left_of(&h, outline);
    h.state_mut().work.selection.shapes = vec![outline, hole, beside];
    h.state_mut().start_xform(Xform::Nest);
    h.state_mut().apply_xform();
    h.run();
    assert!((left_of(&h, hole) - left_of(&h, outline) - apart).abs() < 1e-9, "a piece isn't pulled apart");
    assert!(h.state().work.notices.status.contains('2'), "two parts: {}", h.state().work.notices.status);
    // Three holes of one piece are spaced inside it.
    let (mut h, outline, hole, _) = sheet_with_a_piece();
    let add = |h: &mut Harness<'static, App>, x: f64| {
        let c = [x, 3.0];
        let id =
            h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle(c, 0.1))], Prim::Circle { c, r: 0.1 });
        let piece = h.state().work.doc.vectors.iter().find(|v| v.id() == outline).unwrap().piece;
        h.state_mut().work.doc.vectors.put_in_piece(&[id], piece);
        id
    };
    let (two, three) = (add(&mut h, 3.2), add(&mut h, 3.8));
    let before = box_of(&h, outline);
    h.state_mut().work.selection.shapes = vec![hole, two, three];
    h.state_mut().space_selection(true);
    h.run();
    assert_eq!(box_of(&h, outline), before, "the outline wasn't selected");
    let middle = |h: &Harness<'static, App>, id: u64| {
        let (a, b) = box_of(h, id);
        (a[0] + b[0]) / 2.0
    };
    assert!((middle(&h, two) - (middle(&h, hole) + middle(&h, three)) / 2.0).abs() < 1e-6);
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
        ids.push(h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect(c, 3.0, 3.0, 0.0))], Prim::Free));
    }
    h.state_mut().work.selection.shapes = ids.clone();
    h.state_mut().start_xform(Xform::Nest);
    h.state_mut().apply_xform();
    h.run();
    let doc = &h.state().work.doc;
    assert!(doc.sheets().count() >= 2, "{}", h.state().work.notices.status);
    let on_second = doc.vectors.iter().filter(|v| v.sheet == 1).count();
    assert!(on_second > 0 && on_second < 12);
    assert!(h.state().work.notices.status.contains("sheets"), "{}", h.state().work.notices.status);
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
        h.state_mut().work.doc.job.set_height(5.0);
        let ids: Vec<u64> = (0..3)
            .map(|k| {
                h.state_mut()
                    .work
                    .doc
                    .add_vector(vec![crate::geom::Path::closed(crate::geom::rect([2.0 + k as f64 * 1.5, 2.5], 1.0, 6.0, 0.0))], Prim::Free)
            })
            .collect();
        h.state_mut().work.selection.shapes = ids;
        h.state_mut().start_xform(Xform::Nest);
    };
    let inside = |h: &Harness<'static, App>| {
        h.state().work.doc.vectors.iter().all(|v| {
            let (lo, hi) = crate::geom::bbox(&v.paths).unwrap();
            lo[0] >= -1e-9 && hi[0] <= 10.0 + 1e-9 && lo[1] >= -1e-9 && hi[1] <= 5.0 + 1e-9
        })
    };
    let mut h = harness();
    make(&mut h);
    if let crate::ui::app::LeftForm::Xform(f) = &mut h.state_mut().drawing.in_hand.form {
        assert!(f.nest_turn && f.part_in_part && f.nest_step == 45.0, "the starting values");
        f.nest_turn = false;
    }
    h.state_mut().apply_xform();
    assert!(!inside(&h), "upright they run past the sheet");
    make(&mut h);
    if let crate::ui::app::LeftForm::Xform(f) = &mut h.state_mut().drawing.in_hand.form {
        f.nest_turn = true;
    }
    h.state_mut().apply_xform();
    h.run();
    assert!(inside(&h), "{}", h.state().work.notices.status);
    assert_eq!(h.state().work.doc.sheets().count(), 1);
    for v in &h.state().work.doc.vectors {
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
    let id = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([5.0, 5.0], 2.0, 2.0, 0.0))], Prim::Free);
    h.state_mut().work.selection.shapes = vec![id];
    h.state_mut().start_xform(Xform::Nest);
    if let crate::ui::app::LeftForm::Xform(f) = &mut h.state_mut().drawing.in_hand.form {
        f.border = -1.0;
    }
    h.state_mut().apply_xform();
    let (lo, _) = crate::geom::bbox(&h.state().work.doc.vectors[0].paths).unwrap();
    assert!(lo[0].abs() < 1e-9 && lo[1].abs() < 1e-9, "from the corner itself: {lo:?}");
}

/// Part in part: small parts land in the hole of a frame and move with it.
#[test]
fn nesting_puts_small_parts_in_holes() {
    let mut h = harness();
    h.state_mut().new_file();
    let frame = h.state_mut().work.doc.add_vector(
        vec![
            crate::geom::Path::closed(crate::geom::rect([5.0, 5.0], 6.0, 6.0, 0.0)),
            crate::geom::Path::closed(crate::geom::rect([5.0, 5.0], 4.0, 4.0, 0.0)),
        ],
        Prim::Free,
    );
    let smalls: Vec<u64> = (0..3)
        .map(|k| {
            h.state_mut()
                .work
                .doc
                .add_vector(vec![crate::geom::Path::closed(crate::geom::rect([1.0 + k as f64 * 1.5, 9.0], 1.0, 1.0, 0.0))], Prim::Free)
        })
        .collect();
    let mut all = vec![frame];
    all.extend(&smalls);
    h.state_mut().work.selection.shapes = all;
    h.state_mut().start_xform(Xform::Nest);
    if let crate::ui::app::LeftForm::Xform(f) = &mut h.state_mut().drawing.in_hand.form {
        f.part_in_part = true;
    }
    h.state_mut().apply_xform();
    h.run();
    let doc = &h.state().work.doc;
    let fr = doc.vectors.iter().find(|v| v.id() == frame).unwrap();
    let (flo, fhi) = crate::geom::bbox(&fr.paths[1..]).unwrap();
    for id in &smalls {
        let v = doc.vectors.iter().find(|v| v.id() == *id).unwrap();
        let (lo, hi) = crate::geom::bbox(&v.paths).unwrap();
        assert!(lo[0] >= flo[0] && lo[1] >= flo[1] && hi[0] <= fhi[0] && hi[1] <= fhi[1], "in the hole: {lo:?} {hi:?} vs {flo:?} {fhi:?}");
    }
    // Apart from each other.
    let boxes: Vec<_> =
        smalls.iter().map(|id| crate::geom::bbox(&doc.vectors.iter().find(|v| v.id() == *id).unwrap().paths).unwrap()).collect();
    for i in 0..3 {
        for j in i + 1..3 {
            let (a, b) = (boxes[i], boxes[j]);
            assert!(a.1[0] <= b.0[0] || b.1[0] <= a.0[0] || a.1[1] <= b.0[1] || b.1[1] <= a.0[1], "overlap");
        }
    }
    assert!(h.state().work.notices.status.contains('4'), "{}", h.state().work.notices.status);
}

/// "Last vector is nest boundary": the parts go inside the last shape chosen, which stays put.
#[test]
fn nesting_fills_a_chosen_outline() {
    let mut h = harness();
    h.state_mut().new_file();
    let parts: Vec<u64> = (0..6)
        .map(|k| {
            h.state_mut()
                .work
                .doc
                .add_vector(vec![crate::geom::Path::closed(crate::geom::rect([1.0 + k as f64 * 1.4, 9.3], 1.0, 1.0, 0.0))], Prim::Free)
        })
        .collect();
    let circle = crate::geom::circle([5.0, 4.5], 3.5);
    let ring = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(circle.clone())], Prim::Free);
    let mut chosen = parts.clone();
    chosen.push(ring);
    h.state_mut().work.selection.shapes = chosen;
    h.state_mut().start_xform(Xform::Nest);
    if let crate::ui::app::LeftForm::Xform(f) = &mut h.state_mut().drawing.in_hand.form {
        f.into_boundary = true;
    }
    h.state_mut().apply_xform();
    h.run();
    let doc = &h.state().work.doc;
    assert_eq!(doc.vectors.iter().find(|v| v.id() == ring).unwrap().paths[0].pts, circle, "the outline stays put");
    for id in &parts {
        let (lo, hi) = crate::geom::bbox(&doc.vectors.iter().find(|v| v.id() == *id).unwrap().paths).unwrap();
        for c in [lo, hi, [lo[0], hi[1]], [hi[0], lo[1]]] {
            assert!((c[0] - 5.0).hypot(c[1] - 4.5) <= 3.5, "inside the circle: {c:?}");
        }
    }
    assert!(h.state().work.notices.status.contains("outline"), "{}", h.state().work.notices.status);
}

/// A turn step of 0 means no turning: such a part gets a full turn.
#[test]
fn a_zero_turn_step_means_no_turning() {
    let mut h = harness();
    h.state_mut().new_file();
    h.state_mut().work.doc.job.set_height(5.0);
    let id = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([3.0, 2.5], 1.0, 6.0, 0.0))], Prim::Free);
    h.state_mut().work.selection.shapes = vec![id];
    h.state_mut().start_xform(Xform::Nest);
    if let crate::ui::app::LeftForm::Xform(f) = &mut h.state_mut().drawing.in_hand.form {
        f.nest_turn = true;
        f.nest_step = 0.0;
    }
    h.state_mut().apply_xform();
    let (lo, hi) = crate::geom::bbox(&h.state().work.doc.vectors[0].paths).unwrap();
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
                h.state_mut()
                    .work
                    .doc
                    .add_vector(vec![crate::geom::Path::closed(vec![[x, y - 4.0], [x + 4.0, y - 4.0], [x, y]])], Prim::Free)
            })
            .collect();
        h.state_mut().work.selection.shapes = ids;
        h.state_mut().start_xform(Xform::Nest);
        if let crate::ui::app::LeftForm::Xform(f) = &mut h.state_mut().drawing.in_hand.form {
            f.by_shape = by_shape;
            f.nest_turn = true;
        }
        h.state_mut().apply_xform();
    };
    let mut h = harness();
    make(&mut h, false);
    assert!(h.state().work.doc.sheets().count() > 1, "by their boxes they need two sheets");
    make(&mut h, true);
    let doc = &h.state().work.doc;
    assert_eq!(doc.sheets().count(), 1, "{}", h.state().work.notices.status);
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
    let line = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::open(vec![[6.0, 6.0], [8.0, 7.0]])], Prim::Free);
    h.state_mut().work.selection.shapes = vec![line];
    h.state_mut().start_xform(Xform::Nest);
    h.state_mut().apply_xform();
    assert!(h.state().work.notices.status.contains("No suitable parts"), "{}", h.state().work.notices.status);
    let square =
        h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([5.0, 5.0], 1.0, 1.0, 0.0))], Prim::Free);
    h.state_mut().work.selection.shapes = vec![line, square];
    h.state_mut().start_xform(Xform::Nest);
    h.state_mut().apply_xform();
    let doc = &h.state().work.doc;
    assert_eq!(doc.vectors.iter().find(|v| v.id() == line).unwrap().paths[0].pts[0], [6.0, 6.0], "the line didn't move");
    let (lo, _) = crate::geom::bbox(&doc.vectors.iter().find(|v| v.id() == square).unwrap().paths).unwrap();
    assert!(lo[0] < 1.0 && lo[1] < 1.0, "the square was nested: {lo:?}");
}

/// Copies per part: a square asked for three times is nested three times; nesting into an outline
/// with an open line is refused.
#[test]
fn nesting_makes_the_copies_each_part_asks_for() {
    let mut h = harness();
    h.state_mut().new_file();
    let square =
        h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([5.0, 5.0], 2.0, 2.0, 0.0))], Prim::Free);
    h.state_mut().work.doc.nest_copies.insert(square, 3);
    h.state_mut().work.selection.shapes = vec![square];
    h.state_mut().start_xform(Xform::Nest);
    h.state_mut().apply_xform();
    let doc = &h.state().work.doc;
    assert_eq!(doc.vectors.len(), 3, "{}", h.state().work.notices.status);
    assert!(doc.nest_copies.is_empty(), "the count goes back to one");
    let boxes: Vec<_> = doc.vectors.iter().map(|v| crate::geom::bbox(&v.paths).unwrap()).collect();
    for i in 0..3 {
        for j in i + 1..3 {
            let (a, b) = (boxes[i], boxes[j]);
            assert!(a.1[0] <= b.0[0] || b.1[0] <= a.0[0] || a.1[1] <= b.0[1] || b.1[1] <= a.0[1], "copies overlap");
        }
    }
    // An outline with an open line in it: refused.
    let open_outline = h.state_mut().work.doc.add_vector(
        vec![
            crate::geom::Path::closed(crate::geom::rect([5.0, 5.0], 8.0, 8.0, 0.0)),
            crate::geom::Path::open(vec![[1.0, 1.0], [2.0, 2.0]]),
        ],
        Prim::Free,
    );
    h.state_mut().work.selection.shapes = vec![square, open_outline];
    h.state_mut().start_xform(Xform::Nest);
    if let crate::ui::app::LeftForm::Xform(f) = &mut h.state_mut().drawing.in_hand.form {
        f.into_boundary = true;
    }
    h.state_mut().apply_xform();
    assert!(h.state().work.notices.status.contains("open lines"), "{}", h.state().work.notices.status);
}

/// The copies box shows the count the chosen shapes share, and stays empty when they differ.
#[test]
fn the_copies_box_shows_a_shared_count_or_nothing() {
    let mut h = harness();
    h.state_mut().new_file();
    let a = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([3.0, 3.0], 1.0, 1.0, 0.0))], Prim::Free);
    let b = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([6.0, 6.0], 1.0, 1.0, 0.0))], Prim::Free);
    h.state_mut().work.doc.nest_copies.insert(a, 7);
    h.state_mut().work.doc.nest_copies.insert(b, 9);
    h.state_mut().work.selection.shapes = vec![a, b];
    h.state_mut().start_xform(Xform::Nest);
    h.run();
    let values =
        |h: &Harness<'static, App>| h.get_all_by_role(egui::accesskit::Role::TextInput).filter_map(|n| n.value()).collect::<Vec<String>>();
    let shown = values(&h);
    assert!(!shown.iter().any(|v| v == "7" || v == "9"), "{shown:?}");
    h.state_mut().work.doc.nest_copies.insert(b, 7);
    h.run();
    assert!(values(&h).iter().any(|v| v == "7"), "{:?}", values(&h));
}

#[test]
fn nesting_fills_the_room_left_with_copies() {
    for by_shape in [false, true] {
        let (mut h, ids) = squares_to_nest(&[6.0, 1.0]);
        h.state_mut().work.doc.nest_fill.insert(ids[1]);
        let f = nest_form(&mut h);
        (f.by_shape, f.nest_turn) = (by_shape, false);
        h.state_mut().apply_xform();
        let n = none_overlap(h.state(), 0);
        // The sheet is 10 by 10; a square takes 1.25 with its gap, the big one 6.25.
        assert!((20..=40).contains(&n), "by shape {by_shape}: {n} on the sheet, {}", h.state().work.notices.status);
        assert_eq!(h.state().work.doc.sheets().count(), 1);
        assert!(h.state().work.doc.nest_fill.is_empty(), "asked for once");
    }
    // In an outline too.
    let (mut h, ids) = squares_to_nest(&[1.0, 8.0]);
    h.state_mut().work.doc.nest_fill.insert(ids[0]);
    nest_form(&mut h).into_boundary = true;
    h.state_mut().apply_xform();
    h.state_mut().work.doc.vectors.retain(|v| v.id() != ids[1]);
    let n = none_overlap(h.state(), 0);
    assert!((25..=36).contains(&n), "{n} in the outline");
}

#[test]
fn nesting_goes_on_the_sheet_chosen_and_keeps_clear_of_what_is_there() {
    for by_shape in [false, true] {
        let (mut h, ids) = squares_to_nest(&[3.0, 3.0, 3.0]);
        h.state_mut().add_sheet();
        h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([2.0, 2.0], 3.0, 3.0, 0.0))], Prim::Free);
        h.state_mut().show_sheet(0);
        h.state_mut().work.selection.shapes = ids.clone();
        h.state_mut().start_xform(Xform::Nest);
        let f = nest_form(&mut h);
        (f.nest.sheet, f.nest.around, f.by_shape, f.nest_turn) = (OnSheet::Number(1), true, by_shape, false);
        h.state_mut().apply_xform();
        assert_eq!(none_overlap(h.state(), 1), 4, "by shape {by_shape}: {}", h.state().work.notices.status);
        assert_eq!(h.state().work.doc.active_sheet, 1, "the sheet filled is the one shown");
        assert_eq!(h.state().work.selection.shapes.len(), 3);
        // On a new sheet.
        let f = crate::ui::app::XformForm {
            nest: crate::project::nesting::Where { sheet: OnSheet::New, ..Default::default() },
            ..nest_form_like(&h)
        };
        h.state_mut().drawing.in_hand.form = LeftForm::Xform(f);
        h.state_mut().apply_xform();
        assert_eq!((h.state().work.doc.sheets().count(), none_overlap(h.state(), 2)), (3, 3));
    }
}

#[test]
fn nesting_takes_along_the_other_face_and_the_3d_shapes() {
    let (mut h, ids) = squares_to_nest(&[4.0]);
    let a = h.state_mut();
    (a.work.doc.job.two_sided, a.work.doc.job.flip_around_y) = (true, true);
    // On the other face, seen turned over: the same place mirrored.
    let back = a.work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle([4.5, 5.0], 0.5))], Prim::Free);
    a.work.doc.vectors.last_mut().unwrap().face = 1;
    let circle = vec![crate::geom::Path::closed(crate::geom::circle([5.5, 5.0], 0.5))];
    a.work.doc.components.push(crate::model3d::relief::Component {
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
    let of = |id: u64| middle(&a.work.doc.vectors.iter().find(|v| v.id() == id).unwrap().paths);
    let close = |p: [f64; 2], q: [f64; 2]| assert!((p[0] - q[0]).abs() < 1e-6 && (p[1] - q[1]).abs() < 1e-6, "{p:?} {q:?}");
    close(of(ids[0]), [2.5, 2.5]);
    close(middle(&a.work.doc.components[0].paths), [3.0, 2.5]);
    close(of(back), [7.0, 2.5]);
}
