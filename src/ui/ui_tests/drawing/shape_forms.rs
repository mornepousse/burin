//! The forms of the shape tools: making a shape, changing it, what the form remembers.

use super::*;

#[test]
fn clicking_a_tool_with_its_kind_of_shape_selected_edits_it() {
    let text = Prim::Text { at: [2.0, 2.0], height: 0.8, text: "Ab".into(), style: Default::default() };
    let cases = [
        ("Draw circle", Prim::Circle { c: [3.0, 4.0], r: 1.5 }, "Edit Circle"),
        ("Draw ellipse", Prim::Ellipse { c: [3.0, 4.0], rx: 2.0, ry: 1.0 }, "Edit Ellipse"),
        ("Draw rectangle", Prim::Rect { c: [3.0, 4.0], w: 3.0, h: 2.0, corner: 0.25 }, "Edit Rectangle"),
        ("Draw polygon", Prim::Polygon { c: [3.0, 4.0], r: 1.5, sides: 5 }, "Edit Polygon"),
        ("Draw star", Prim::Star { c: [3.0, 4.0], outer: 1.5, inner: 0.5, points: 7 }, "Edit Star"),
        ("Draw arc", Prim::Arc { c: [3.0, 4.0], r: 1.5, start: 10.0, sweep: 90.0 }, "Edit Arc"),
        ("Draw spiral", Prim::Spiral { c: [3.0, 4.0], r: 1.5, turns: 2.0 }, "Edit Spiral"),
        ("Draw text", text, "Edit Text"),
    ];
    for (tool, prim, _title) in cases {
        let (mut h, id) = job_with_shape(prim.clone());
        let steps = h.state().work.undo.len();
        click(&mut h, tool);
        {
            let a = h.state();
            let LeftForm::Draw(f) = &a.drawing.in_hand.form else { panic!("{tool}: the form is open") };
            assert_eq!(f.editing, Some(id), "{tool}");
            assert_eq!(f.prim().as_ref().map(|p| format!("{p:?}")), Some(format!("{prim:?}")), "{tool}: the form shows the shape");
            assert_eq!(a.work.selection.shapes, vec![id], "{tool}: it stays selected");
        }
        // A change goes to the same shape, in one step of undo.
        if let LeftForm::Draw(f) = &mut h.state_mut().drawing.in_hand.form {
            f.c = [6.0, 6.0];
        }
        h.run();
        click(&mut h, "Apply");
        let a = h.state();
        assert_eq!(a.work.doc.vectors.len(), 1, "{tool}: no second shape");
        assert_eq!(a.work.doc.vectors[0].id(), id);
        assert_eq!(a.work.undo.len(), steps + 1, "{tool}");
        let moved = a.work.doc.vectors[0].prim().paths();
        assert_eq!(a.work.doc.vectors[0].paths, moved, "{tool}");
        assert_ne!(format!("{:?}", a.work.doc.vectors[0].prim()), format!("{prim:?}"), "{tool}: it changed");
        h.state_mut().do_undo();
        assert_eq!(format!("{:?}", h.state().work.doc.vectors[0].prim()), format!("{prim:?}"), "{tool}");
    }
}

#[test]
fn the_form_says_when_it_is_editing() {
    let (mut h, _) = job_with_shape(Prim::Circle { c: [3.0, 4.0], r: 1.5 });
    click(&mut h, "Draw circle");
    h.get_by_label("Changes go to the selected shape. Draw on the sheet for a new one.");
    let (mut h, _) = job_with_shape(Prim::Circle { c: [3.0, 4.0], r: 1.5 });
    h.state_mut().work.selection.shapes.clear();
    h.run();
    click(&mut h, "Draw circle");
    h.get_by_label("Shift-click a shape to change it here.");
}

#[test]
fn another_kind_or_several_shapes_still_make_a_new_one() {
    let (mut h, _) = job_with_shape(Prim::Circle { c: [3.0, 4.0], r: 1.5 });
    click(&mut h, "Draw rectangle");
    let LeftForm::Draw(f) = &h.state().drawing.in_hand.form else { panic!("the form is open") };
    assert_eq!(f.editing, None);
    assert!(h.state().work.selection.shapes.is_empty());
    click(&mut h, "Apply");
    assert_eq!(h.state().work.doc.vectors.len(), 2);

    let (mut h, a) = job_with_shape(Prim::Circle { c: [3.0, 4.0], r: 1.5 });
    let circle = Prim::Circle { c: [7.0, 7.0], r: 1.0 };
    let b = h.state_mut().work.doc.add_vector(circle.paths(), circle);
    h.state_mut().work.selection.shapes = vec![a, b];
    h.run();
    click(&mut h, "Draw circle");
    let LeftForm::Draw(f) = &h.state().drawing.in_hand.form else { panic!("the form is open") };
    assert_eq!(f.editing, None, "which one would it be?");
}

#[test]
fn shapes_that_forgot_what_they_were_are_recognised_by_their_form() {
    for (tool, paths) in [
        ("Draw circle", Path::closed(circle([3.0, 4.0], 1.5))),
        ("Draw ellipse", Path::closed(ellipse([3.0, 4.0], 2.0, 1.0))),
        ("Draw rectangle", Path::closed(rect([3.0, 4.0], 3.0, 2.0, 0.0))),
    ] {
        let mut h = harness();
        click(&mut h, "Start a new project");
        click(&mut h, "OK");
        let id = h.state_mut().work.doc.add_vector(vec![paths], Prim::Free);
        h.state_mut().work.selection.shapes = vec![id];
        h.run();
        click(&mut h, tool);
        let LeftForm::Draw(f) = &h.state().drawing.in_hand.form else { panic!("{tool}: the form is open") };
        assert_eq!(f.editing, Some(id), "{tool}");
        assert!((f.c[0] - 3.0).abs() < 1e-6 && (f.c[1] - 4.0).abs() < 1e-6, "{tool}: {:?}", f.c);
        match tool {
            "Draw circle" => assert!((f.r - 1.5).abs() < 1e-6),
            "Draw ellipse" => assert!((f.rx - 2.0).abs() < 1e-6 && (f.ry - 1.0).abs() < 1e-6),
            _ => assert!((f.w - 3.0).abs() < 1e-6 && (f.h - 2.0).abs() < 1e-6),
        }
    }
}

#[test]
fn a_shape_moved_keeps_its_place_in_the_form_and_a_reshaped_one_is_not_trusted() {
    let (mut h, _) = job_with_shape(Prim::Circle { c: [3.0, 4.0], r: 1.5 });
    h.state_mut().work.translate_selected(1.0, 1.0);
    h.run();
    click(&mut h, "Draw circle");
    let LeftForm::Draw(f) = &h.state().drawing.in_hand.form else { panic!("the form is open") };
    assert!((f.c[0] - 4.0).abs() < 1e-6 && (f.c[1] - 5.0).abs() < 1e-6, "{:?}", f.c);

    // A star dragged out of shape can't be rebuilt from its old numbers.
    let (mut h, id) = job_with_shape(Prim::Star { c: [3.0, 4.0], outer: 1.5, inner: 0.5, points: 7 });
    h.state_mut().work.doc.vectors[0].paths[0].pts[0][0] += 0.7;
    h.run();
    click(&mut h, "Draw star");
    let LeftForm::Draw(f) = &h.state().drawing.in_hand.form else { panic!("the form is open") };
    assert_eq!(f.editing, None);
    let _ = id;
}

/// A shape's form places it by any of nine points of its box (here its bottom left corner),
/// counted from the same point of the selected shape; Enter in the form draws it, as Apply does.
#[test]
fn a_shape_is_placed_by_a_corner_from_the_selection_and_enter_draws_it() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    // A triangle from (4, 4) to (6, 6): selected, it is what the new shape is placed from.
    let id = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(vec![[4.0, 4.0], [6.0, 4.0], [5.0, 6.0]])], Prim::Free);
    h.state_mut().work.selection.shapes = vec![id];
    h.run();
    h.state_mut().start_draw(crate::project::DrawKind::Rect);
    if let LeftForm::Draw(f) = &mut h.state_mut().drawing.in_hand.form {
        (f.c, f.w, f.h, f.corner) = ([10.0, 10.0], 2.0, 1.0, 0.0);
    }
    h.run();
    h.get_by_label("Placed by BottomLeft").click();
    h.run();
    h.get_by_label("From the selection").click();
    h.run();
    // The rectangle's bottom left (9, 9.5) from the triangle's (4, 4).
    assert!(h.query_all_by_value("5.0").count() >= 1 && h.query_all_by_value("5.5").count() >= 1, "X and Y from the triangle's corner");
    h.get_all_by_value("5.0").next().unwrap().focus();
    h.run();
    h.get_all_by_value("5.0").next().unwrap().type_text("1");
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    assert_eq!(h.state().work.doc.vectors.len(), 2, "Enter drew it");
    let (lo, hi) = crate::geom::bbox(&h.state().work.doc.vectors[1].paths).unwrap();
    // "1" replaced the whole of "5.0" (a box reached is all chosen): 1 from the triangle's corner.
    assert!((lo[0] - 5.0).abs() < 1e-9 && (lo[1] - 9.5).abs() < 1e-9 && (hi[0] - lo[0] - 2.0).abs() < 1e-9, "{lo:?} {hi:?}");
}

/// The person's report: a circle given as a diameter stays so for the next circle; a click
/// places a circle of the form's size there (holes on a square's corners, one click each); a
/// dragged circle's size is free of any rounding with the grid's snap off.
#[test]
fn circles_keep_the_diameter_go_down_with_a_click_and_drag_to_free_sizes() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().work.doc.job.units = crate::project::Units::Mm;
    h.state_mut().work.doc.job.set_width(200.0);
    h.state_mut().work.doc.job.set_height(200.0);
    h.state_mut().drawing.view2d.camera.auto_fit = true;
    h.state_mut().drawing.view2d.camera.rect = egui::Rect::NOTHING;
    h.state_mut().drawing.view2d.snap = false;
    h.state_mut().start_draw(crate::project::DrawKind::Circle);
    h.run();
    h.get_by_label("Diameter").click();
    h.run();
    h.state_mut().drawing.in_hand.form = LeftForm::None;
    h.state_mut().start_draw(crate::project::DrawKind::Circle);
    h.run();
    let LeftForm::Draw(f) = &h.state().drawing.in_hand.form else { panic!("the circle form") };
    assert!(f.use_dia, "the diameter is still chosen");
    // Two holes of 5 across, one click each.
    if let LeftForm::Draw(f) = &mut h.state_mut().drawing.in_hand.form {
        f.r = 2.5;
    }
    h.run();
    for at in [[50.0, 50.0], [150.0, 50.0]] {
        let p = h.state().drawing.view2d.camera.to_screen(at);
        click_at(&mut h, p);
    }
    assert_eq!(h.state().work.doc.vectors.len(), 2, "a circle per click");
    for (v, at) in h.state().work.doc.vectors.iter().zip([[50.0, 50.0], [150.0, 50.0]]) {
        let (lo, hi) = crate::geom::bbox(&v.paths).unwrap();
        assert!(((lo[0] + hi[0]) / 2.0 - at[0]).abs() < 0.5 && (hi[0] - lo[0] - 5.0).abs() < 0.01, "{lo:?} {hi:?}");
    }
    // A dragged one: 2.3 out makes 4.6 across, as dragged (snap is off).
    let (a, b) = (h.state().drawing.view2d.camera.to_screen([100.0, 150.0]), h.state().drawing.view2d.camera.to_screen([102.3, 150.0]));
    drag(&mut h, a, b);
    let v = h.state().work.doc.vectors.last().unwrap();
    let (lo, hi) = crate::geom::bbox(&v.paths).unwrap();
    assert_eq!(h.state().work.doc.vectors.len(), 3);
    assert!((hi[0] - lo[0] - 4.6).abs() < 0.01, "a free diameter: {}", hi[0] - lo[0]);
}

/// A dragged circle's radius, from a project of 200 mm with the snap as given.
fn dragged_radius(snap: bool, by: f64) -> (f64, f64) {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().work.doc.job.units = crate::project::Units::Mm;
    h.state_mut().work.doc.job.set_width(200.0);
    h.state_mut().work.doc.job.set_height(200.0);
    h.state_mut().drawing.view2d.camera.auto_fit = true;
    h.state_mut().drawing.view2d.camera.rect = egui::Rect::NOTHING;
    h.state_mut().drawing.view2d.snap = snap;
    h.state_mut().start_draw(crate::project::DrawKind::Circle);
    h.run();
    let step = h.state().drawing.view2d.grid_steps().0;
    let (a, b) =
        (h.state().drawing.view2d.camera.to_screen([100.0, 100.0]), h.state().drawing.view2d.camera.to_screen([100.0 + by, 100.0]));
    drag(&mut h, a, b);
    let (lo, hi) = crate::geom::bbox(&h.state().work.doc.vectors.last().unwrap().paths).unwrap();
    ((hi[0] - lo[0]) / 2.0, step)
}

/// The person's wish: with the grid's snap off a dragged size is completely free (no whole
/// millimetres, like holding Alt); with it on, it goes by the grid's step.
#[test]
fn a_dragged_size_is_free_with_snap_off_and_on_the_step_with_snap_on() {
    let (free, _) = dragged_radius(false, 23.37);
    assert!((free - 23.37).abs() < 0.05 && (free - free.round()).abs() > 0.1, "free: {free}");
    let (snapped, step) = dragged_radius(true, 23.37);
    assert!(step > 0.0 && ((snapped / step) - (snapped / step).round()).abs() < 1e-6, "{snapped} on the step {step}");
}

/// Every kind of shape keeps its form's sizes and choices for the next time: a rectangle drawn
/// 30 × 12 with rounded corners of 2, placed by its bottom left, comes back so.
#[test]
fn each_shapes_form_keeps_its_last_sizes_and_choices() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().start_draw(crate::project::DrawKind::Rect);
    if let LeftForm::Draw(f) = &mut h.state_mut().drawing.in_hand.form {
        (f.w, f.h, f.corner, f.anchor) = (30.0, 12.0, 2.0, Datum::BottomLeft);
    }
    h.run();
    h.state_mut().drawing.in_hand.form = LeftForm::None;
    h.state_mut().start_draw(crate::project::DrawKind::Circle);
    h.run();
    h.state_mut().start_draw(crate::project::DrawKind::Rect);
    h.run();
    let LeftForm::Draw(f) = &h.state().drawing.in_hand.form else { panic!("the rectangle form") };
    assert_eq!((f.w, f.h, f.corner, f.anchor), (30.0, 12.0, 2.0, Datum::BottomLeft));
    // The circle's own settings are its own.
    let circle = h.state().shape_forms.draw_memory.iter().map(|(_, m)| m).find(|m| m.kind == crate::project::DrawKind::Circle).unwrap();
    assert_eq!(circle.anchor, Datum::Centre);
}

/// Sums in every value box: whole-number boxes round "8*3" to 24, as the others work it out.
#[test]
fn sums_are_worked_out_in_whole_number_boxes_too() {
    assert_eq!(crate::ui::whole_number("8*3"), Some(24));
    assert_eq!(crate::ui::whole_number("12"), Some(12));
    assert_eq!(crate::ui::whole_number("10/4"), Some(3), "2.5 rounds up");
    assert_eq!(crate::ui::typed_value("8*3"), Some(24.0));
    assert_eq!(crate::ui::drawing::canvas::typed_numbers("8*3, 2+1"), Some(vec![24.0, 3.0]));
}

#[test]
fn dragging_inside_a_rectangles_corner_rounds_it() {
    let (mut h, id) = job_with_shape(Prim::Rect { c: [5.0, 5.0], w: 6.0, h: 4.0, corner: 0.0 });
    let corner = |h: &Harness<'static, App>| match h.state().work.doc.vectors.iter().find(|v| v.id() == id).unwrap().prim() {
        Prim::Rect { corner, .. } => *corner,
        _ => panic!("no longer a rectangle"),
    };
    assert!(h.state().corner_handles().is_empty(), "none until the handles show");
    h.state_mut().work.selection.handles_on = Some(vec![id]);
    h.run();
    let handles = h.state().corner_handles();
    let scale = h.state().drawing.view2d.camera.scale;
    // The top right one, inwards: down and to the left.
    drag(&mut h, handles[2], handles[2] + vec2(-scale, scale));
    assert!((corner(&h) - 1.0).abs() < 0.04, "rounded by {}", corner(&h));
    // As far as the shorter side allows.
    let handles = h.state().corner_handles();
    drag(&mut h, handles[0], handles[0] + vec2(3.0 * scale, -3.0 * scale));
    assert_eq!(corner(&h), 2.0);
    // And back to square, each drag its own undo step.
    let handles = h.state().corner_handles();
    drag(&mut h, handles[0], handles[0] + vec2(-3.0 * scale, 3.0 * scale));
    assert_eq!(corner(&h), 0.0);
    click(&mut h, "Undo");
    assert_eq!(corner(&h), 2.0);
    click(&mut h, "Undo");
    click(&mut h, "Undo");
    assert_eq!(corner(&h), 0.0);
}

#[test]
fn an_open_rectangle_form_follows_its_corners_being_dragged() {
    let (mut h, id) = job_with_shape(Prim::Rect { c: [5.0, 5.0], w: 6.0, h: 4.0, corner: 0.0 });
    let shape = h.state().work.doc.vectors[0].clone();
    let mut form = crate::project::DrawForm::new(crate::project::DrawKind::Rect, &h.state().work.doc.job);
    assert!(form.load_shape(&shape));
    form.editing = Some(id);
    form.formulas.insert("corner".into(), "1/4".into());
    h.state_mut().drawing.in_hand.form = LeftForm::Draw(form);
    h.run();
    let handles = h.state().corner_handles();
    let scale = h.state().drawing.view2d.camera.scale;
    drag(&mut h, handles[1], handles[1] + vec2(-0.5 * scale, -0.5 * scale));
    assert_eq!(h.state().work.doc.vectors.len(), 1, "no new shape drawn");
    let LeftForm::Draw(f) = &h.state().drawing.in_hand.form else { panic!("the form closed") };
    assert!((f.corner - 0.5).abs() < 0.04, "{}", f.corner);
    assert_eq!(f.editing, Some(id));
    assert!(f.formulas.get("corner").is_none_or(|sum| sum.is_empty()), "its sum no longer holds: {:?}", f.formulas);
}

/// A transform keeps its last values: an offset of 3 comes back 3, not a share of the board;
/// and a value set in millimetres doesn't come back in an inch job.
#[test]
fn a_transform_keeps_its_last_values_in_the_same_unit() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().work.doc.set_units(crate::project::Units::Mm);
    h.state_mut().start_xform(Xform::Offset);
    let LeftForm::Xform(f) = &h.state().drawing.in_hand.form else { panic!("the offset form") };
    assert_eq!(f.distance, 5.0, "a round first value, whatever the board");
    if let LeftForm::Xform(f) = &mut h.state_mut().drawing.in_hand.form {
        f.distance = 3.0;
    }
    h.run();
    h.state_mut().drawing.in_hand.form = LeftForm::None;
    h.state_mut().start_xform(Xform::Fillet);
    h.run();
    h.state_mut().start_xform(Xform::Offset);
    let LeftForm::Xform(f) = &h.state().drawing.in_hand.form else { panic!("the offset form") };
    assert_eq!(f.distance, 3.0, "as last left");
    h.state_mut().drawing.in_hand.form = LeftForm::None;
    h.state_mut().work.doc.set_units(crate::project::Units::Inches);
    h.state_mut().start_xform(Xform::Offset);
    let LeftForm::Xform(f) = &h.state().drawing.in_hand.form else { panic!("the offset form") };
    assert_eq!(f.distance, 0.2, "not 3 inches");
}

/// A new job's heights: 15 mm to travel at and slow down from, not 0.2 mm.
#[test]
fn a_new_job_travels_high_enough() {
    let mut doc = crate::project::Doc::default();
    doc.set_units(crate::project::Units::Mm);
    assert!((doc.machine.safe_z() - 15.0).abs() < 1e-9, "{}", doc.machine.safe_z());
    assert!((doc.machine.plunge_gap() - 15.0).abs() < 1e-9, "{}", doc.machine.plunge_gap());
    assert!((doc.machine.home()[2] - 25.0).abs() < 1e-9, "{}", doc.machine.home()[2]);
}
