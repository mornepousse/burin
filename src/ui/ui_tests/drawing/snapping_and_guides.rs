//! The grid, catching on shapes, and guides.

use super::*;

#[test]
fn the_grid_button_turns_on_a_grid_with_real_contrast() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    assert!(!h.state().drawing.view2d.grid);
    click(&mut h, "Show grid");
    assert!(h.state().drawing.view2d.grid);
    let (fine, bold) = h.state().drawing.view2d.grid_steps();
    assert!(fine > 0.0 && (bold / fine - 5.0).abs() < 1e-9);
    assert!(fine * h.state().drawing.view2d.camera.scale as f64 >= 16.0, "fine lines are far enough apart to see");
    let gap = |a: egui::Color32, b: egui::Color32| (a.r() as i32 - b.r() as i32).abs();
    use crate::ui::theme::*;
    assert!(gap(GRID_FINE, SHEET) >= 15, "fine lines stand out from the sheet");
    assert!(gap(GRID_BOLD, SHEET) >= 40, "bold lines stand out more");
    assert!(gap(GRID_BOLD_DARK(), WORKSPACE()) >= 20, "and around the sheet too");
    click(&mut h, "Show grid");
    assert!(!h.state().drawing.view2d.grid);
}

#[test]
fn a_line_drawn_from_a_corner_starts_exactly_on_it() {
    let mut h = job_with_square([3.3, 3.3]);
    h.state_mut().drawing.view2d.snap = false;
    h.state_mut().work.selection.shapes.clear();
    h.run();
    click(&mut h, "Draw circle");
    // Press a few pixels off the square's corner.
    let at = h.state().drawing.view2d.camera.to_screen([2.3, 2.3]) + vec2(3.0, -3.0);
    let to = at + vec2(120.0, -40.0);
    drag(&mut h, at, to);
    let LeftForm::Draw(f) = &h.state().drawing.in_hand.form else { panic!("the form stays open") };
    assert_eq!(h.state().work.doc.vectors.len(), 2);
    let _ = f;
    let v = h.state().work.doc.vectors.last().unwrap();
    // A circle is drawn from its centre, which landed on the corner.
    let (c, _) = crate::geom::as_circle(&v.paths[0]).unwrap();
    assert!((c[0] - 2.3).abs() < 1e-3 && (c[1] - 2.3).abs() < 1e-3, "{c:?}");
}

#[test]
fn a_shape_dragged_by_its_corner_lands_on_another_shapes_corner() {
    let mut h = job_with_square([3.3, 3.3]);
    h.state_mut().drawing.view2d.snap = false;
    let other =
        h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([7.7, 7.7], 1.0, 1.0, 0.0))], Prim::Free);
    let _ = other;
    let sel = h.state().work.selection.shapes.clone();
    h.state_mut().work.selection.handles_on = Some(sel);
    h.run();
    let from = h.state().drawing.view2d.camera.to_screen([4.3, 4.3]) + vec2(-2.0, 2.0);
    let to = h.state().drawing.view2d.camera.to_screen([7.2, 7.2]) + vec2(3.0, -3.0);
    drag(&mut h, from, to);
    let (_, hi) = crate::geom::bbox(&h.state().work.doc.vectors[0].paths).unwrap();
    assert!((hi[0] - 7.2).abs() < 1e-3 && (hi[1] - 7.2).abs() < 1e-3, "{hi:?}");
}

#[test]
fn guides_come_out_of_the_rulers_and_go_back_in() {
    let mut h = job_with_square([3.3, 3.3]);
    h.state_mut().drawing.view2d.snap = false;
    h.state_mut().work.selection.shapes.clear();
    h.run();
    let steps = h.state().work.undo.len();
    let at = h.state().drawing.view2d.camera.to_screen([7.0, 7.0]);
    let ruler = egui::pos2(at.x, h.state().layout.view_rect.top() - 10.0);
    drag(&mut h, ruler, at);
    assert_eq!(h.state().work.doc.guides.len(), 1);
    let g = h.state().work.doc.guides[0];
    assert!(!g.vertical, "pulled down from the top ruler it runs across");
    assert!((g.at - 7.0).abs() < 0.03, "{g:?}");
    assert_eq!(h.state().work.undo.len(), steps + 1);
    // Picked up again, moved.
    let on = h.state().drawing.view2d.camera.to_screen([8.5, g.at]);
    let to = h.state().drawing.view2d.camera.to_screen([8.5, 8.0]);
    drag(&mut h, on, to);
    assert_eq!(h.state().work.doc.guides.len(), 1);
    assert!((h.state().work.doc.guides[0].at - 8.0).abs() < 0.03);
    // Dropped back on the ruler, gone; undo brings it back.
    let on = h.state().drawing.view2d.camera.to_screen([8.5, 8.0]);
    let off = egui::pos2(on.x, h.state().layout.view_rect.top() - 10.0);
    drag(&mut h, on, off);
    assert!(h.state().work.doc.guides.is_empty());
    h.state_mut().do_undo();
    assert_eq!(h.state().work.doc.guides.len(), 1);
}

#[test]
fn the_side_ruler_gives_an_upright_guide_and_the_toolbar_switch_works() {
    let mut h = job_with_square([3.3, 3.3]);
    h.state_mut().drawing.view2d.snap = false;
    h.run();
    let at = h.state().drawing.view2d.camera.to_screen([7.0, 6.0]);
    let ruler = egui::pos2(h.state().layout.view_rect.left() - 10.0, at.y);
    drag(&mut h, ruler, at);
    assert!(h.state().work.doc.guides[0].vertical);
    assert!(h.state().drawing.view2d.snap_shapes);
    click(&mut h, "Snap to shapes");
    assert!(!h.state().drawing.view2d.snap_shapes);
}

#[test]
fn the_grid_and_the_snap_count_from_the_moved_zero() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().work.doc.job.set_origin([3.137, 2.271]);
    h.state_mut().drawing.view2d.snap = true;
    h.state_mut().drawing.view2d.snap_shapes = false;
    h.state_mut().drawing.view2d.guides_shown = false;
    h.run();
    let step = h.state().drawing.view2d.grid_steps().0;
    let got = h.state().snapped([6.0, 7.0]);
    for (value, zero) in [(got[0], 3.137), (got[1], 2.271)] {
        let lines = (value - zero) / step;
        assert!((lines - lines.round()).abs() < 1e-9, "{value} is {lines} steps from the zero");
    }
    // Back in the corner, as it always was.
    h.state_mut().work.doc.job.set_origin([0.0, 0.0]);
    let got = h.state().snapped([6.0, 7.0]);
    assert!((got[0] / step - (got[0] / step).round()).abs() < 1e-9);
}

#[test]
fn locked_guides_stay_where_they_are() {
    let mut h = job_with_square([1.0, 1.0]);
    h.state_mut().work.doc.guides.push(crate::project::Guide::straight(true, 6.0));
    h.run();
    let at = h.state().drawing.view2d.camera.to_screen([6.0, 6.0]);
    assert_eq!(h.state().guide_at(at), Some(0));
    h.state_mut().drawing.view2d.guides_locked = true;
    assert_eq!(h.state().guide_at(at), None);
}

/// A set grid spacing is what pointer positions snap to, whatever the zoom; 0 goes back to
/// following the zoom.
#[test]
fn a_set_grid_spacing_is_snapped_to() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().drawing.view2d.snap = true;
    h.state_mut().drawing.view2d.snap_shapes = false;
    h.state_mut().drawing.view2d.guides_shown = false;
    h.state_mut().drawing.view2d.grid_spacing = 0.75;
    let p = h.state().snapped([1.1, 2.0]);
    let zero = h.state().work.doc.job.origin();
    let on = |v: f64, z: f64| (((v - z) / 0.75).round() * 0.75 + z - v).abs() < 1e-9;
    assert!(on(p[0], zero[0]) && on(p[1], zero[1]), "{p:?}");
    h.state_mut().drawing.view2d.grid_spacing = 0.0;
    assert!(h.state().drawing.view2d.grid_steps().0 > 0.0);
}

/// The person's requests about guides: they catch on shapes while dragged, have a window with
/// their position and angle, can be turned at an angle, and can be deleted from their menu.
#[test]
fn guides_catch_on_shapes_turn_and_are_edited_and_deleted() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().drawing.view2d.snap = false;
    let (w, ht) = (h.state().work.doc.job.width(), h.state().work.doc.job.height());
    let (cx, cy) = (w * 0.6, ht * 0.5);
    h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([cx, cy], w / 4.0, ht / 4.0, 0.0))], Prim::Free);
    h.state_mut().work.selection.shapes.clear();
    h.run();
    let px = 1.0 / h.state().drawing.view2d.camera.scale as f64;
    let corner = [cx - w / 8.0, cy - ht / 8.0];
    // Dragged, a guide catches on the shape's corner as it goes near it.
    h.state_mut().work.doc.guides.push(crate::project::Guide::straight(true, w * 0.1));
    h.state_mut().drawing.view2d.drag = crate::ui::drawing::types::Drag::Guide(0);
    let near = h.state().drawing.view2d.camera.to_screen([corner[0] + 3.0 * px, corner[1] + 2.0 * px]);
    let view = h.state().drawing.view2d.camera.rect;
    h.state_mut().drag_guide(0, Some(near), true, view);
    assert!((h.state().work.doc.guides[0].at - corner[0]).abs() < 1e-9, "{:?} {corner:?}", h.state().work.doc.guides[0]);
    h.state_mut().drag_guide(0, Some(near), false, view);
    // Its window: a double click on it, away from the shape.
    let on = h.state().drawing.view2d.camera.to_screen([corner[0], ht * 0.92]);
    h.ctx.options_mut(|o| o.input_options.max_double_click_delay = 3.0);
    for _ in 0..20 {
        h.step();
    }
    click_at(&mut h, on);
    click_at(&mut h, on);
    assert_eq!(h.state().drawing.guides.open, Some(0));
    h.get_by_label("Guide");
    // Turned to 30 degrees about its point, it catches the pointer anywhere along it.
    let undo = h.state().work.undo.len();
    {
        let g = &mut h.state_mut().work.doc.guides[0];
        g.pivot = ht * 0.2;
        g.set_angle(30.0);
    }
    let g = h.state().work.doc.guides[0];
    assert!(!g.is_straight() && (g.angle() - 30.0).abs() < 1e-9);
    assert_eq!(g.point(), [corner[0], ht * 0.2]);
    let reach = 60.0 * px;
    let along = [corner[0] + reach * 30f64.to_radians().cos(), ht * 0.2 + reach * 30f64.to_radians().sin()];
    let hit = h.state().smart_snap([along[0] + 1.5 * px, along[1] - 2.0 * px]).expect("caught by the guide");
    assert_eq!(hit.kind, crate::project::snap::SnapKind::Guide);
    assert!(g.distance(hit.at) < 1e-9);
    // Back to upright: a plain guide again, at the same X.
    h.state_mut().work.doc.guides[0].set_angle(90.0);
    let mut plain = crate::project::Guide::straight(true, corner[0]);
    plain.pivot = ht * 0.2;
    assert_eq!(h.state().work.doc.guides[0], plain);
    // Delete from the window's own button; it can be undone.
    h.run();
    click(&mut h, "Delete guide");
    assert!(h.state().work.doc.guides.is_empty() && h.state().drawing.guides.open.is_none());
    assert!(h.state().work.undo.len() > undo);
    // View > Guide Lines > Add a Guide... makes one through the zero and opens its window.
    h.state_mut().add_guide();
    h.run();
    assert_eq!(h.state().work.doc.guides.len(), 1);
    assert_eq!(h.state().drawing.guides.open, Some(0));
    // An old file's guide (no angle) is still a plain one.
    let old: crate::project::Guide = serde_json::from_str(r#"{"vertical":false,"at":3.5}"#).unwrap();
    assert_eq!(old, crate::project::Guide::straight(false, 3.5));
}

/// The person's report: moving a shape grabbed by its edge, its centre couldn't be put on another's.
/// Now the selection's own points (its centre among them) catch, wherever it was grabbed.
#[test]
fn a_moved_shape_catches_by_its_centre_wherever_it_was_grabbed() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().drawing.view2d.snap = false;
    let (w, ht) = (h.state().work.doc.job.width(), h.state().work.doc.job.height());
    let unit = w.min(ht) / 10.0;
    // A circle to line up on, and a square to move.
    let target = [w * 0.3, ht * 0.5];
    let circle = Prim::Circle { c: target, r: unit };
    h.state_mut().work.doc.add_vector(circle.paths(), circle);
    let sq = h
        .state_mut()
        .work
        .doc
        .add_vector(vec![crate::geom::Path::closed(crate::geom::rect([w * 0.7, ht * 0.3], unit, unit, 0.0))], Prim::Free);
    h.state_mut().work.selection.shapes = vec![sq];
    h.state_mut().work.selection.handles_on = Some(vec![sq]);
    h.run();
    let px = 1.0 / h.state().drawing.view2d.camera.scale as f64;
    let centre = |h: &Harness<'static, App>| {
        let (lo, hi) = box_of(h, sq);
        [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0]
    };
    // Grabbed on its right edge, dropped with its centre 3 pixels off the circle's centre.
    let c0 = centre(&h);
    let grab = [c0[0] + unit / 2.0 - 1.0 * px, c0[1]];
    let drop = [grab[0] + (target[0] - c0[0]) + 3.0 * px, grab[1] + (target[1] - c0[1]) - 2.0 * px];
    let (from, to) = (h.state().drawing.view2d.camera.to_screen(grab), h.state().drawing.view2d.camera.to_screen(drop));
    drag(&mut h, from, to);
    let c = centre(&h);
    assert!((c[0] - target[0]).abs() < 1e-9 && (c[1] - target[1]).abs() < 1e-9, "{c:?} vs {target:?}");
}
