//! Moving, resizing and turning the selection: handles, arrow keys, typed values.

use super::*;

#[test]
fn the_arrow_keys_move_the_selection_further_with_modifiers() {
    let mut h = job_with_square([5.0, 5.0]);
    let x = square_left(&h);
    let top = |h: &Harness<'static, App>| h.state().work.doc.vectors[0].paths[0].pts.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
    let y = top(&h);
    h.key_press(Key::ArrowRight);
    h.run();
    assert!((square_left(&h) - x - 0.05).abs() < 1e-9, "one step");
    h.key_press_modifiers(Modifiers::SHIFT, Key::ArrowRight);
    h.run();
    assert!((square_left(&h) - x - 0.55).abs() < 1e-9, "ten steps");
    h.key_press_modifiers(Modifiers::COMMAND, Key::ArrowLeft);
    h.run();
    assert!((square_left(&h) - x + 4.45).abs() < 1e-9, "a hundred steps");
    h.key_press_modifiers(Modifiers::ALT, Key::ArrowRight);
    h.run();
    assert!((square_left(&h) - x + 4.445).abs() < 1e-9, "a tenth of a step");
    h.key_press(Key::ArrowUp);
    h.run();
    assert!((top(&h) - y - 0.05).abs() < 1e-9);
    h.key_press(Key::ArrowDown);
    h.key_press(Key::ArrowDown);
    h.run();
    assert!((top(&h) - y + 0.05).abs() < 1e-9);
}

#[test]
fn ctrl_and_shift_with_an_arrow_move_a_fixed_distance() {
    let both = Modifiers::COMMAND | Modifiers::SHIFT;
    let mut h = job_with_square([5.0, 5.0]);
    let x = square_left(&h);
    h.key_press_modifiers(both, Key::ArrowRight);
    h.run();
    assert!((square_left(&h) - x - 0.125).abs() < 1e-9, "in inches");
    h.state_mut().work.doc.set_units(Units::Mm);
    h.run();
    let x = square_left(&h);
    h.key_press_modifiers(both, Key::ArrowRight);
    h.run();
    assert!((square_left(&h) - x - 0.1).abs() < 1e-9, "in millimetres");
}

#[test]
fn an_arrow_step_is_a_round_number_in_millimetres() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().work.doc.set_units(Units::Mm);
    h.run();
    let x = square_left(&h);
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert!((square_left(&h) - x - 1.0).abs() < 1e-9);
}

#[test]
fn arrows_need_a_selection_and_leave_typing_alone() {
    let mut h = job_with_square([5.0, 5.0]);
    let x = square_left(&h);
    h.state_mut().work.selection.shapes.clear();
    h.run();
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert_eq!(square_left(&h), x);
    assert!(h.state().work.undo.is_empty() || h.state().work.undo.len() == 1 && !h.state().drawing.view2d.nudging);
    // With the cursor in a number box the arrow belongs to the box.
    let id = h.state().work.doc.vectors[0].id();
    h.state_mut().work.selection.shapes = vec![id];
    h.state_mut().start_xform(Xform::Move);
    h.run();
    h.get_all_by_role(egui::accesskit::Role::TextInput).next().unwrap().click();
    h.run();
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert_eq!(square_left(&h), x);
}

#[test]
fn the_select_tool_mirrors_and_turns_from_the_keyboard() {
    let mut h = job_with_square([5.0, 5.0]);
    let shape = |h: &Harness<'static, App>| crate::geom::bbox(&h.state().work.doc.vectors[0].paths).unwrap();
    let first = |h: &Harness<'static, App>| h.state().work.doc.vectors[0].paths[0].pts[0];
    let (lo, hi) = shape(&h);
    let (w, size) = (h.state().work.doc.job.width(), hi[0] - lo[0]);
    let start = first(&h);

    // About its own middle: it stays where it is, with its points swapped over.
    h.key_press(egui::Key::H);
    h.run();
    assert!((first(&h)[0] - (lo[0] + hi[0] - start[0])).abs() < 1e-9 && (first(&h)[1] - start[1]).abs() < 1e-9);
    assert!((shape(&h).0[0] - lo[0]).abs() < 1e-9);
    h.key_press(egui::Key::H);
    h.run();
    h.key_press(egui::Key::V);
    h.run();
    assert!((first(&h)[1] - (lo[1] + hi[1] - start[1])).abs() < 1e-9 && (first(&h)[0] - start[0]).abs() < 1e-9);
    h.key_press(egui::Key::V);
    h.run();

    // Shift: about the job's middle.
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::H);
    h.run();
    assert!((shape(&h).0[0] - (w - hi[0])).abs() < 1e-9);
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::H);
    h.run();

    // Ctrl: a copy, which ends up selected. Ctrl+V doesn't mirror.
    let original = h.state().work.doc.vectors[0].id();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::H);
    h.run();
    assert_eq!(h.state().work.doc.vectors.len(), 2);
    assert!(!h.state().work.selection.shapes.contains(&original));
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::V);
    h.run();
    assert_eq!(h.state().work.doc.vectors.len(), 2, "Ctrl+V doesn't make a mirrored copy");
    h.state_mut().work.doc.vectors.truncate(1);
    h.state_mut().work.selection.shapes = vec![original];
    h.run();

    // 9 anticlockwise and 0 clockwise, by 45 degrees about the middle.
    h.key_press(egui::Key::Num9);
    h.run();
    let (a, b) = shape(&h);
    assert!((b[0] - a[0] - size * 2f64.sqrt()).abs() < 1e-6);
    assert!(((a[0] + b[0]) - (lo[0] + hi[0])).abs() < 1e-6);
    let turned = first(&h);
    let (x, y) = (start[0] - (lo[0] + hi[0]) / 2.0, start[1] - (lo[1] + hi[1]) / 2.0);
    let k = std::f64::consts::FRAC_1_SQRT_2;
    assert!((turned[0] - ((lo[0] + hi[0]) / 2.0 + (x - y) * k)).abs() < 1e-6, "anticlockwise");
    h.key_press(egui::Key::Num0);
    h.run();
    assert!((first(&h)[0] - start[0]).abs() < 1e-6 && (first(&h)[1] - start[1]).abs() < 1e-6);
}

#[test]
fn clicking_what_is_selected_changes_between_moving_and_resizing() {
    let mut h = job_with_square([5.0, 5.0]);
    let id = h.state().work.doc.vectors[0].id();
    h.state_mut().work.selection.shapes.clear();
    h.run();
    let edge = {
        let (lo, hi) = crate::geom::bbox(&h.state().work.doc.vectors[0].paths).unwrap();
        h.state().drawing.view2d.camera.to_screen([hi[0], (lo[1] + hi[1]) / 2.0])
    };
    click_at(&mut h, edge);
    assert_eq!(h.state().work.selection.shapes, [id]);
    assert!(h.state().handle_rects().is_empty(), "the first click is for moving");
    click_at(&mut h, edge);
    assert_eq!(h.state().work.selection.shapes, [id], "still selected");
    assert_eq!(h.state().handle_rects().len(), 8, "the next shows the handles");
    click_at(&mut h, edge);
    assert!(h.state().handle_rects().is_empty(), "and the next takes them away");
    click_at(&mut h, edge);
    assert_eq!(h.state().handle_rects().len(), 8);
    // Selecting afresh starts again for moving.
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(h.state().handle_rects().is_empty());
    click_at(&mut h, edge);
    let empty = h.state().drawing.view2d.camera.to_screen([0.2, 0.2]);
    click_at(&mut h, empty);
    assert!(h.state().work.selection.shapes.is_empty());
    click_at(&mut h, edge);
    assert_eq!(h.state().work.selection.shapes, [id]);
    assert!(h.state().handle_rects().is_empty(), "what was on before doesn't come back");
}

#[test]
fn a_turned_square_can_be_resized_by_its_handles() {
    // Resizing a turned square used to stretch it millions of times from a side handle and stop the program.
    let mut h = job_with_square([5.0, 5.0]);
    let id = h.state().work.doc.vectors[0].id();
    h.state_mut().work.selection.shapes = vec![id];
    h.state_mut().work.selection.handles_on = Some(vec![id]);
    h.run();
    let turn = h.state().rotate_handles()[2];
    let centre = h.state().drawing.view2d.camera.to_screen(h.state().work.rotation_centre().unwrap());
    drag(&mut h, turn, centre + (turn - centre).rot90() * 0.3 + (turn - centre) * 0.7);
    let size = |h: &Harness<'static, App>| {
        // Its own width and height: the handles follow its turn.
        let b = h.state().turned_box().unwrap();
        (b.hi[0] - b.lo[0], b.hi[1] - b.lo[1])
    };
    for k in 0..8 {
        h.state_mut().work.selection.shapes = vec![id];
        h.state_mut().work.selection.handles_on = Some(vec![id]);
        h.run();
        let (w, tall) = size(&h);
        let (at, _) = h.state().handle_rects()[k];
        let away = if k >= 4 {
            if k % 2 == 0 {
                egui::vec2(0.0, 30.0)
            } else {
                egui::vec2(30.0, 0.0)
            }
        } else {
            egui::vec2(25.0, 25.0)
        };
        drag(&mut h, at, at + away);
        let (nw, nh) = size(&h);
        assert!(nw < 20.0 && nh < 20.0, "handle {k}: {nw} x {nh}");
        if k == 4 || k == 6 {
            assert!(
                (nw - w).abs() < 1e-6 && (nh - tall).abs() > 1e-3,
                "a top or bottom handle only changes the height: {w} {tall} -> {nw} {nh}"
            );
        }
        if k == 5 || k == 7 {
            assert!((nh - tall).abs() < 1e-6 && (nw - w).abs() > 1e-3, "a side handle only changes the width: {w} {tall} -> {nw} {nh}");
        }
    }
}

#[test]
fn with_handles_a_side_stretches_one_way_and_without_them_nothing_moves() {
    let mut h = job_with_square([5.0, 5.0]);
    let (lo, hi) = crate::geom::bbox(&h.state().work.doc.vectors[0].paths).unwrap();
    let (w, tall) = (hi[0] - lo[0], hi[1] - lo[1]);
    let side = h.state().drawing.view2d.camera.to_screen([hi[0], (lo[1] + hi[1]) / 2.0]);
    let further = h.state().drawing.view2d.camera.to_screen([hi[0] + 1.0, (lo[1] + hi[1]) / 2.0]);
    let size = |h: &Harness<'static, App>| {
        let (a, b) = crate::geom::bbox(&h.state().work.doc.vectors[0].paths).unwrap();
        (a, b[0] - a[0], b[1] - a[1])
    };
    let id = h.state().work.doc.vectors[0].id();
    // Selected, no handles (the first selection mode): dragging there changes nothing, as
    // a selection is only dragged with its handles on.
    h.state_mut().work.selection.shapes = vec![id];
    h.state_mut().work.selection.handles_on = None;
    h.run();
    drag(&mut h, side, further);
    let (at, nw, nh) = size(&h);
    assert!((nw - w).abs() < 1e-6 && (nh - tall).abs() < 1e-6, "same size");
    assert!((at[0] - lo[0]).abs() < 1e-9, "not moved");
    h.state_mut().work.selection.shapes = vec![id];
    h.run();
    // With them: the left side stays, and only the width changes.
    h.state_mut().work.selection.handles_on = Some(vec![id]);
    h.run();
    // The handle is drawn 8 pixels out from the side.
    let out = egui::vec2(8.0, 0.0);
    assert!((h.state().handle_rects()[5].0 - (side + out)).length() < 0.01);
    drag(&mut h, side + out, further + out);
    let (at, nw, nh) = size(&h);
    assert!((at[0] - lo[0]).abs() < 1e-6, "the far side stays");
    assert!((nw - w - 1.0).abs() < 0.1, "{nw}");
    assert!((nh - tall).abs() < 1e-6, "the height doesn't change");
}

#[test]
fn ctrl_shift_v_makes_a_mirrored_copy_about_the_job_centre() {
    let mut h = job_with_square([1.0, 1.0]);
    let height = h.state().work.doc.job.height();
    let (lo, hi) = crate::geom::bbox(&h.state().work.doc.vectors[0].paths).unwrap();
    h.key_press_modifiers(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::V);
    h.run();
    assert_eq!(h.state().work.doc.vectors.len(), 2);
    let (a, b) = crate::geom::bbox(&h.state().work.doc.vectors[1].paths).unwrap();
    assert!((a[1] - (height - hi[1])).abs() < 1e-9 && (b[1] - (height - lo[1])).abs() < 1e-9);
}

#[test]
fn corners_keep_proportions_unless_alt_is_held() {
    // A box 4 wide, 2 high, from its bottom left corner: the shorter way wins.
    let got = keep_proportions([4.0, 2.0], [8.0, 2.5], [0.0, 0.0]);
    assert!((got[0] - 5.0).abs() < 1e-9 && (got[1] - 2.5).abs() < 1e-9, "{got:?}");
    let got = keep_proportions([4.0, 2.0], [3.0, 6.0], [0.0, 0.0]);
    assert!((got[0] - 3.0).abs() < 1e-9 && (got[1] - 1.5).abs() < 1e-9, "{got:?}");
    // Across the anchor it comes out mirrored, still in proportion.
    let got = keep_proportions([4.0, 2.0], [-8.0, -1.0], [0.0, 0.0]);
    assert!((got[0] + 2.0).abs() < 1e-9 && (got[1] + 1.0).abs() < 1e-9, "{got:?}");

    // Anticlockwise is positive on the sheet; Alt goes in steps of 15.
    assert!((turned_degrees([0.0, 0.0], [1.0, 0.0], [0.0, 1.0], false) - 90.0).abs() < 1e-9);
    assert!((turned_degrees([0.0, 0.0], [1.0, 0.0], [0.0, -1.0], false) + 90.0).abs() < 1e-9);
    let at = |d: f64| [d.to_radians().cos(), d.to_radians().sin()];
    for (mouse, wanted) in [(22.0, 15.0), (23.0, 30.0), (-22.0, -15.0), (-23.0, -30.0), (5.0, 0.0)] {
        assert!((turned_degrees([0.0, 0.0], [1.0, 0.0], at(mouse), true) - wanted).abs() < 1e-9, "{mouse}");
    }
}

/// A long thin shape (100 x 5) pulled by its corner along a diagonal that crosses the place where
/// the pointer's own distances swap: the corner must follow without a jump, and the proportions stay
/// exact. (Choosing the leading side by pointer distance gave a leap from 198 to 10 wide there.)
#[test]
fn a_long_thin_shape_pulled_by_its_corner_follows_smoothly_in_proportion() {
    let (start, anchor) = ([100.0, 5.0], [0.0, 0.0]);
    let mut last: Option<[f64; 2]> = None;
    for k in 0..=2000 {
        let t = k as f64 * 0.01;
        let got = keep_proportions(start, [20.0 - t, t], anchor);
        assert!((got[0] / got[1] - 20.0).abs() < 1e-9 * 20.0, "ratio at {t}: {got:?}");
        if let Some(before) = last {
            let jump = (got[0] - before[0]).hypot(got[1] - before[1]);
            assert!(jump < 0.5, "a leap of {jump} at {t}: {before:?} to {got:?}");
        }
        last = Some(got);
    }
    // Only the more limiting side counts, so the shape stays inside the pointer's box.
    let got = keep_proportions(start, [50.0, 4.0], anchor);
    assert!((got[0] - 50.0).abs() < 1e-9 && (got[1] - 2.5).abs() < 1e-9, "{got:?}");
    // Dragged on to the other side of the anchor: mirrored on that axis, still in proportion.
    let got = keep_proportions(start, [-50.0, 4.0], anchor);
    assert!((got[0] + 50.0).abs() < 1e-9 && (got[1] - 2.5).abs() < 1e-9, "{got:?}");
    // At the anchor itself: a hair of the shape stays (never zero, so it can come back), in proportion.
    let got = keep_proportions(start, anchor, anchor);
    assert!(got[0] > 0.0 && got[1] > 0.0 && (got[0] / got[1] - 20.0).abs() < 1e-6, "{got:?}");
    // A shape with no height keeps no height and follows the width.
    let got = keep_proportions([10.0, 0.0], [4.0, 3.0], anchor);
    assert!((got[0] - 4.0).abs() < 1e-9 && got[1] == 0.0, "{got:?}");
}

#[test]
fn dragging_a_turning_handle_turns_the_selection_about_its_centre() {
    let mut h = job_with_square([5.0, 5.0]);
    let id = h.state().work.doc.vectors[0].id();
    let (lo, hi) = crate::geom::bbox(&h.state().work.doc.vectors[0].paths).unwrap();
    let middle = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    assert!(h.state().rotate_handles().is_empty(), "nothing until a click on the selection");
    h.state_mut().work.selection.handles_on = Some(vec![id]);
    h.run();
    let handles = h.state().rotate_handles();
    assert_eq!(handles.len(), 4);
    assert_eq!(h.state().handle_rects().len(), 8, "the resizing handles are still there");
    // Beyond the corner, on the outside.
    assert!(
        handles[0].x < h.state().drawing.view2d.camera.to_screen(lo).x && handles[0].y > h.state().drawing.view2d.camera.to_screen(lo).y
    );

    // A quarter turn round the middle.
    let start = handles[2];
    let c = h.state().drawing.view2d.camera.to_screen(middle);
    let turned = c + egui::vec2(start.y - c.y, c.x - start.x);
    drag(&mut h, start, turned);
    let (a, b) = crate::geom::bbox(&h.state().work.doc.vectors[0].paths).unwrap();
    assert!((a[0] - lo[0]).abs() < 1e-3 && (b[1] - hi[1]).abs() < 1e-3, "a square turned a quarter is the same square: {a:?} {b:?}");
    let first = h.state().work.doc.vectors[0].paths[0].pts[0];
    h.state_mut().do_undo();
    h.run();
    let back = h.state().work.doc.vectors[0].paths[0].pts[0];
    assert!((first[0] - back[0]).abs() + (first[1] - back[1]).abs() > 0.1, "the points really moved, and undo takes them back");

    // The centre can be moved, and then that's what it turns about.
    h.state_mut().work.selection.shapes = vec![id];
    h.state_mut().work.selection.handles_on = Some(vec![id]);
    h.run();
    let c = h.state().drawing.view2d.camera.to_screen(h.state().work.rotation_centre().unwrap());
    let elsewhere = h.state().drawing.view2d.camera.to_screen([lo[0] - 1.0, lo[1] - 1.0]);
    drag(&mut h, c, elsewhere);
    let moved = h.state().work.rotation_centre().unwrap();
    assert!((moved[0] - (lo[0] - 1.0)).abs() < 0.2 && (moved[1] - (lo[1] - 1.0)).abs() < 0.2, "{moved:?}");
    assert!(crate::geom::bbox(&h.state().work.doc.vectors[0].paths).unwrap().0[0] == lo[0], "moving the centre moves nothing else");
    let start = h.state().rotate_handles()[2];
    let c = h.state().drawing.view2d.camera.to_screen(moved);
    drag(&mut h, start, c + egui::vec2(start.y - c.y, c.x - start.x));
    let (a, _) = crate::geom::bbox(&h.state().work.doc.vectors[0].paths).unwrap();
    assert!((a[0] - lo[0]).abs() > 0.5, "it swung round the new centre: {a:?}");
}

#[test]
fn a_value_typed_while_dragging_makes_the_move_exact() {
    let mut h = job_with_square([3.0, 3.0]);
    let id = h.state().work.doc.vectors[0].id();
    let first = |h: &Harness<'static, App>| h.state().work.doc.vectors[0].paths[0].pts[0];
    let before = first(&h);
    h.state_mut().work.selection.shapes = vec![id];
    // Dragged 1 to the right so far; typing 3,4 makes it exactly that.
    h.state_mut().work.translate_selected(1.0, 0.0);
    h.state_mut().drawing.view2d.drag = Drag::Move { last: [6.0, 5.0], start: [5.0, 5.0] };
    h.run();
    h.input_mut().events.push(egui::Event::Text("3,4".into()));
    h.run();
    assert_eq!(h.state().drawing.view2d.typed, "3,4");
    h.key_press(egui::Key::Enter);
    h.run();
    let now = first(&h);
    assert!((now[0] - before[0] - 3.0).abs() < 1e-9 && (now[1] - before[1] - 4.0).abs() < 1e-9, "{before:?} {now:?}");
    assert!(matches!(h.state().drawing.view2d.drag, Drag::None));

    // One number: that distance along the way it was going.
    let before = first(&h);
    h.state_mut().work.translate_selected(0.0, 1.0);
    h.state_mut().drawing.view2d.drag = Drag::Move { last: [5.0, 6.0], start: [5.0, 5.0] };
    h.input_mut().events.push(egui::Event::Text("2.5".into()));
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    let now = first(&h);
    assert!((now[0] - before[0]).abs() < 1e-9 && (now[1] - before[1] - 2.5).abs() < 1e-9);

    // A turn: exactly the angle typed, from where it started. Keys like 9 don't turn it as well.
    let orig = vec![h.state().work.doc.vectors[0].clone()];
    let (lo, hi) = crate::geom::bbox(&orig[0].paths).unwrap();
    let centre = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    h.state_mut().drawing.view2d.drag = Drag::Rotate { centre, start: [hi[0], centre[1]], orig: orig.clone() };
    h.input_mut().events.push(egui::Event::Text("90".into()));
    h.key_press(egui::Key::Num9);
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    let p0 = orig[0].paths[0].pts[0];
    let p1 = h.state().work.doc.vectors[0].paths[0].pts[0];
    let expect = [centre[0] - (p0[1] - centre[1]), centre[1] + (p0[0] - centre[0])];
    assert!((p1[0] - expect[0]).abs() < 1e-9 && (p1[1] - expect[1]).abs() < 1e-9, "{p1:?} {expect:?}");
    assert!(crate::ui::drawing::canvas::typed_numbers("1,2,3").is_none() && crate::ui::drawing::canvas::typed_numbers("-1.5").is_some());
}

/// The arrow keys move a selection in either mode, handles showing or not: any non-empty
/// selection is nudged, the handles flag only widening
/// what is redrawn. Only dragging waits for the handles.
#[test]
fn the_arrows_move_a_selection_without_its_handles() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().work.selection.handles_on = None;
    h.run();
    let before = crate::geom::bbox(&h.state().work.doc.vectors[0].paths).unwrap();
    h.key_press(egui::Key::ArrowRight);
    h.run();
    let after = crate::geom::bbox(&h.state().work.doc.vectors[0].paths).unwrap();
    assert!(after.0[0] > before.0[0], "moved right: {before:?} → {after:?}");
}

/// A picture chosen with a click is moved by its middle, sized by a corner and turned by the round
/// handle, and Delete takes it off.
#[test]
fn a_picture_is_moved_sized_and_turned_by_its_handles() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let img = crate::project::pictures::Image { w: 20, h: 10, rgba: std::sync::Arc::new(vec![120; 800]) };
    h.state_mut().place_bitmap("photo".into(), "photo".into(), img);
    h.state_mut().work.doc.bitmaps[0].width = 4.0;
    h.state_mut().work.doc.bitmaps[0].at = [3.0, 4.0];
    h.run();
    let at = |h: &Harness<'static, App>, p: [f64; 2]| h.state().drawing.view2d.camera.to_screen(p);
    let p = at(&h, [3.5, 4.5]);
    click_at(&mut h, p);
    assert_eq!(h.state().drawing.pictures.chosen, Some(0));
    let (from, to) = (at(&h, [5.0, 5.0]), at(&h, [4.0, 6.0]));
    drag(&mut h, from, to);
    let b = h.state().work.doc.bitmaps[0].clone();
    assert!((b.at[0] - 2.0).abs() < 0.1 && (b.at[1] - 5.0).abs() < 0.1, "{:?}", b.at);
    // Its top right corner, half as far from the bottom left one.
    let corner = |h: &Harness<'static, App>, k: usize| at(h, h.state().work.doc.bitmaps[0].corners(h.state().picture_tall(0).unwrap())[k]);
    let (from, to) = (corner(&h, 2), corner(&h, 0).lerp(corner(&h, 2), 0.5));
    drag(&mut h, from, to);
    let c = h.state().work.doc.bitmaps[0].clone();
    assert!((c.width - 2.0).abs() < 0.1 && (c.at[0] - b.at[0]).abs() < 1e-6, "{c:?}");
    // A quarter turn, anticlockwise: from above its top to the left of it.
    let middle = corner(&h, 0).lerp(corner(&h, 2), 0.5);
    let up = corner(&h, 2).lerp(corner(&h, 3), 0.5) - egui::vec2(0.0, 26.0);
    drag(&mut h, up, middle + egui::vec2(up.y - middle.y, 0.0));
    let angle = h.state().work.doc.bitmaps[0].angle;
    assert!((angle - 90.0).abs() < 3.0, "{angle}");
    // What's carved or traced from it turns with it.
    assert_eq!(h.state_mut().photo_source(0).map(|p| p.angle), Some(angle));
    h.state_mut().do_undo();
    assert_eq!(h.state().work.doc.bitmaps[0].angle, 0.0);
    h.key_press(egui::Key::Delete);
    h.run();
    assert!(h.state().work.doc.bitmaps.is_empty());
}

#[test]
fn a_turned_shape_keeps_its_own_box() {
    let (mut h, id) = job_with_shape(Prim::Rect { c: [5.0, 5.0], w: 4.0, h: 2.0, corner: 0.0 });
    h.state_mut().turn_selected(30.0);
    h.state_mut().work.selection.handles_on = Some(vec![id]);
    h.run();
    let size = |h: &Harness<'static, App>| {
        let b = h.state().turned_box().unwrap();
        (b.angle.round(), ((b.hi[0] - b.lo[0]) * 1e4).round() / 1e4, ((b.hi[1] - b.lo[1]) * 1e4).round() / 1e4)
    };
    assert_eq!(size(&h), (30.0, 4.0, 2.0));
    // Its right side pulled out along its own turn: longer, and still a rectangle.
    let (at, _) = h.state().handle_rects()[5];
    let out = egui::vec2(30f32.to_radians().cos(), -30f32.to_radians().sin());
    drag(&mut h, at, at + out * 60.0);
    let (angle, w, tall) = size(&h);
    assert!(angle == 30.0 && w > 4.1 && tall == 2.0, "{angle} {w} {tall}");
    let p = h.state().work.doc.vectors[0].paths[0].pts.clone();
    let side = |a: usize, b: usize| [p[b][0] - p[a][0], p[b][1] - p[a][1]];
    let (u, v) = (side(0, 1), side(1, 2));
    assert!((u[0] * v[0] + u[1] * v[1]).abs() < 1e-6, "its corners are square");

    // The size form gives the rectangle's own width, and mirrors within the box.
    let a = h.state_mut();
    let mut f = crate::ui::app::XformForm::new(Xform::Scale, &a.work.doc.job);
    (f.sx, f.sy, f.keep_ratio) = (50.0, 100.0, false);
    a.drawing.in_hand.form = LeftForm::Xform(f);
    a.apply_xform();
    let half = size(&h);
    assert!(half.0 == 30.0 && (half.1 - w / 2.0).abs() < 1e-3 && half.2 == 2.0, "{half:?}");
    let b = h.state().box_turned().unwrap();
    h.state_mut().mirror_in_box(b, true, None, false);
    assert_eq!(size(&h), half);
    // It's kept in the project, and can be set straight.
    let again = crate::project::Doc::from_text(&h.state().work.doc.to_text().unwrap()).unwrap();
    assert!((again.vectors[0].turn - 30.0).abs() < 1e-6);
    h.state_mut().straighten_box();
    assert_eq!(size(&h).0, 0.0);
    // Stretched along the sheet instead it slants: its box is the sheet's again.
    h.state_mut().work.doc.vectors[0].turn = 30.0;
    h.state_mut().work.map_selected(|p| [p[0] * 2.0, p[1]]);
    assert_eq!(h.state().work.doc.vectors[0].turn, 0.0);
}

/// The square of `job_with_square` with a second layer made and the square put on it, its handles
/// on, snapping off; and a point on its left side with one 2 units to the right of it, on screen.
fn square_on_a_second_layer() -> (Harness<'static, App>, u64, Pos2, Pos2) {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().drawing.view2d.snap = false;
    h.state_mut().work.doc.layers.push(crate::project::Layer::named("Second"));
    let layer = h.state().work.doc.layers.len() - 1;
    h.state_mut().work.doc.vectors[0].layer = layer;
    let id = h.state().work.doc.vectors[0].id();
    h.state_mut().work.selection.handles_on = Some(vec![id]);
    h.run();
    let (lo, hi) = crate::geom::bbox(&h.state().work.doc.vectors[0].paths).unwrap();
    let y = (lo[1] + hi[1]) / 2.0;
    let camera = &h.state().drawing.view2d.camera;
    let (from, to) = (camera.to_screen([lo[0], y]), camera.to_screen([lo[0] + 2.0, y]));
    (h, id, from, to)
}

#[test]
fn alt_drag_moves_a_copy_and_leaves_the_shape() {
    let (mut h, id, from, to) = square_on_a_second_layer();
    let original = h.state().work.doc.vectors[0].clone();
    h.event(egui::Event::ModifiersChanged(Modifiers::ALT));
    drag(&mut h, from, to);
    h.event(egui::Event::ModifiersChanged(Modifiers::NONE));
    h.run();
    let doc = &h.state().work.doc;
    assert_eq!(doc.vectors.len(), 2, "a copy made");
    assert_eq!(doc.vectors[0].id(), id);
    assert_eq!(doc.vectors[0].paths, original.paths, "the original stays where it was");
    let copy = &doc.vectors[1];
    assert_eq!(copy.layer, original.layer, "the copy on the original's layer");
    let moved = crate::geom::bbox(&copy.paths).unwrap().0[0] - crate::geom::bbox(&original.paths).unwrap().0[0];
    assert!((moved - 2.0).abs() < 0.05, "the copy is what moved: {moved}");
    assert_eq!(h.state().work.selection.shapes, vec![copy.id()], "the copy is chosen");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run();
    let doc = &h.state().work.doc;
    assert_eq!(doc.vectors.len(), 1, "one undo takes the copy away");
    assert_eq!(doc.vectors[0].paths, original.paths);
}

#[test]
fn alt_click_makes_no_copy_and_a_plain_drag_only_moves() {
    let (mut h, _, from, to) = square_on_a_second_layer();
    h.event(egui::Event::ModifiersChanged(Modifiers::ALT));
    click_at(&mut h, from);
    h.event(egui::Event::ModifiersChanged(Modifiers::NONE));
    h.run();
    assert_eq!(h.state().work.doc.vectors.len(), 1, "a click makes no copy");
    let id = h.state().work.doc.vectors[0].id();
    h.state_mut().work.selection.shapes = vec![id];
    h.state_mut().work.selection.handles_on = Some(vec![id]);
    h.run();
    let x = square_left(&h);
    drag(&mut h, from, to);
    assert_eq!(h.state().work.doc.vectors.len(), 1, "no copy without Alt");
    assert!((square_left(&h) - x - 2.0).abs() < 0.05, "moved");
}

#[test]
fn alt_drag_copies_a_shape_not_chosen_yet() {
    let (mut h, id, from, to) = square_on_a_second_layer();
    h.state_mut().work.selection.shapes.clear();
    h.state_mut().work.selection.handles_on = None;
    h.run();
    h.event(egui::Event::ModifiersChanged(Modifiers::ALT));
    drag(&mut h, from, to);
    h.event(egui::Event::ModifiersChanged(Modifiers::NONE));
    h.run();
    let doc = &h.state().work.doc;
    assert_eq!(doc.vectors.len(), 2);
    assert_eq!(doc.vectors[0].id(), id);
    assert!((crate::geom::bbox(&doc.vectors[1].paths).unwrap().0[0] - square_left(&h) - 2.0).abs() < 0.05);
}
