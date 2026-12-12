//! Groups and pieces: shapes that go together.

use super::*;

#[test]
fn g_groups_and_u_ungroups_from_the_keyboard() {
    let mut h = job_with_square([5.0, 5.0]);
    let c = [2.0, 2.0];
    let other = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle(c, 0.5))], Prim::Circle { c, r: 0.5 });
    let first = h.state().work.doc.vectors[0].id();
    h.state_mut().work.selection.shapes = vec![first, other];
    h.run();
    h.key_press(Key::G);
    h.run();
    assert_eq!(h.state().work.doc.vectors.len(), 1);
    assert!(h.state().work.doc.vectors[0].is_group());
    // Clicking any shape in it takes the whole group, which moves as one.
    h.key_press(Key::ArrowRight);
    h.run();
    h.key_press(Key::U);
    h.run();
    assert_eq!(h.state().work.doc.vectors.len(), 2);
    let circle = h.state().work.doc.vectors.iter().find(|v| v.id() == other).unwrap().prim().clone();
    let Prim::Circle { c: moved, .. } = circle else { panic!("{circle:?}") };
    assert!((moved[0] - 2.05).abs() < 1e-9, "{moved:?}");
    // With Shift it takes every level.
    h.key_press(Key::G);
    h.run();
    let inner = h.state().work.selection.shapes[0];
    let extra = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle([8.0, 8.0], 0.5))], Prim::Free);
    h.state_mut().work.selection.shapes = vec![inner, extra];
    h.run();
    h.key_press(Key::G);
    h.run();
    h.key_press_modifiers(Modifiers::SHIFT, Key::U);
    h.run();
    assert_eq!(h.state().work.doc.vectors.len(), 3);
    assert!(h.state().work.doc.vectors.iter().all(|v| !v.is_group()));
}

#[test]
fn edit_objects_has_buttons_to_group_and_ungroup() {
    let mut h = job_with_square([5.0, 5.0]);
    let enabled = |h: &Harness<'static, App>, label: &str| !h.get_by_label(label).accesskit_node().is_disabled();
    h.state_mut().work.selection.shapes.clear();
    h.run();
    assert!(!enabled(&h, "Group") && !enabled(&h, "Ungroup") && !enabled(&h, "Ungroup All"), "nothing to do yet");
    let c = [2.0, 2.0];
    let (first, other) = (
        h.state().work.doc.vectors[0].id(),
        h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle(c, 0.5))], Prim::Circle { c, r: 0.5 }),
    );
    h.state_mut().work.selection.shapes = vec![first, other];
    h.run();
    assert!(enabled(&h, "Group"));
    click(&mut h, "Group");
    assert!(h.state().work.doc.vectors[0].is_group());
    assert!(!enabled(&h, "Group"), "one group selected: nothing to group it with");
    assert!(enabled(&h, "Ungroup") && enabled(&h, "Ungroup All"));
    click(&mut h, "Ungroup");
    assert_eq!(h.state().work.doc.vectors.len(), 2);
    click(&mut h, "Group");
    let inner = h.state().work.selection.shapes[0];
    let extra = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle([8.0, 8.0], 0.5))], Prim::Free);
    h.state_mut().work.selection.shapes = vec![inner, extra];
    h.run();
    click(&mut h, "Group");
    click(&mut h, "Ungroup All");
    assert_eq!(h.state().work.doc.vectors.len(), 3, "every level");
    assert!(h.state().work.doc.vectors.iter().all(|v| !v.is_group()));
}

#[test]
fn a_piece_keeps_each_shape_selectable_alone_but_moves_together() {
    let (mut h, outline, hole, beside) = sheet_with_a_piece();
    assert_eq!(h.state().work.doc.vectors.len(), 3, "still separate shapes");
    // Clicking the hole takes the hole alone, as a toolpath needs.
    h.state_mut().work.selection.shapes.clear();
    h.run();
    let at = h.state().drawing.view2d.camera.to_screen([3.25, 3.0]);
    click_at(&mut h, at);
    assert_eq!(h.state().work.selection.shapes, [hole]);
    // Moving it brings the rest of the piece, and nothing else.
    let (o, b, s) = (left_of(&h, outline), left_of(&h, hole), left_of(&h, beside));
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert!((left_of(&h, outline) - o - 0.05).abs() < 1e-9 && (left_of(&h, hole) - b - 0.05).abs() < 1e-9);
    assert_eq!(left_of(&h, beside), s);
    assert_eq!(h.state().work.selection.shapes, [hole], "still only the hole selected");
    // Its own circle goes along as a circle.
    let v = h.state().work.doc.vectors.iter().find(|v| v.id() == hole).unwrap();
    assert!(matches!(v.prim(), Prim::Circle { c, .. } if (c[0] - 3.05).abs() < 1e-9));
}

#[test]
fn a_shape_can_be_adjusted_alone_in_its_piece() {
    let (mut h, outline, hole, _) = sheet_with_a_piece();
    h.state_mut().work.selection.shapes = vec![hole];
    h.run();
    click(&mut h, "Adjust Alone");
    let (o, b) = (left_of(&h, outline), left_of(&h, hole));
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert_eq!(left_of(&h, outline), o, "the rest stays where it is");
    assert!((left_of(&h, hole) - b - 0.05).abs() < 1e-9);
    click(&mut h, "Adjust Alone");
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert!((left_of(&h, outline) - o - 0.05).abs() < 1e-9, "linked again");
    // Its size only ever changes for what's selected.
    let width = |h: &Harness<'static, App>, id| {
        let (lo, hi) = crate::geom::bbox(&h.state().work.doc.vectors.iter().find(|v| v.id() == id).unwrap().paths).unwrap();
        hi[0] - lo[0]
    };
    let before = width(&h, outline);
    h.state_mut().resize_each(Some(1.0), None, None, Datum::Centre, false);
    h.run();
    assert!((width(&h, hole) - 1.0).abs() < 1e-6);
    assert_eq!(width(&h, outline), before);
}

#[test]
fn a_piece_can_be_selected_whole_and_released() {
    let (mut h, outline, hole, beside) = sheet_with_a_piece();
    h.state_mut().work.selection.shapes = vec![hole];
    h.run();
    click(&mut h, "Select Piece");
    let mut got = h.state().work.selection.shapes.clone();
    got.sort_unstable();
    let mut want = vec![outline, hole];
    want.sort_unstable();
    assert_eq!(got, want);
    click(&mut h, "Release Piece");
    assert!(h.state().work.doc.vectors.iter().all(|v| v.piece.is_none()));
    h.state_mut().work.selection.shapes = vec![hole];
    h.run();
    let o = left_of(&h, outline);
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert_eq!(left_of(&h, outline), o, "no longer linked");
    let _ = beside;
}

#[test]
fn a_group_becomes_a_piece_of_its_own_shapes_with_their_kinds() {
    let mut h = job_with_square([3.0, 3.0]);
    let outline = h.state().work.doc.vectors[0].id();
    let c = [3.0, 3.0];
    let hole =
        h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle(c, 0.25))], Prim::Circle { c, r: 0.25 });
    h.state_mut().work.selection.shapes = vec![outline, hole];
    h.run();
    click(&mut h, "Group");
    assert_eq!(h.state().work.doc.vectors.len(), 1);
    click(&mut h, "Make Piece");
    assert_eq!(h.state().work.doc.vectors.len(), 2);
    let piece = h.state().work.doc.vectors[0].piece;
    assert!(piece.is_some() && h.state().work.doc.vectors.iter().all(|v| v.piece == piece && !v.is_group()));
    assert!(matches!(h.state().work.doc.vectors.iter().find(|v| v.id() == hole).unwrap().prim(), Prim::Circle { .. }));
}

#[test]
fn a_whole_piece_copied_is_a_new_piece_and_part_of_one_stays_in_it() {
    let (mut h, outline, hole, _) = sheet_with_a_piece();
    h.state_mut().work.selection.shapes = vec![outline, hole];
    h.state_mut().copy_selected();
    h.state_mut().paste();
    h.run();
    let copies = h.state().work.selection.shapes.clone();
    let piece_of = |h: &Harness<'static, App>, id: u64| h.state().work.doc.vectors.iter().find(|v| v.id() == id).unwrap().piece;
    assert_eq!(copies.len(), 2);
    assert_eq!(piece_of(&h, copies[0]), piece_of(&h, copies[1]));
    assert!(piece_of(&h, copies[0]).is_some());
    assert_ne!(piece_of(&h, copies[0]), piece_of(&h, outline), "moves on its own");
    // Another hole copied within the piece belongs to it.
    h.state_mut().work.selection.shapes = vec![hole];
    h.state_mut().copy_selected();
    h.state_mut().paste();
    h.run();
    let extra = h.state().work.selection.shapes[0];
    assert_eq!(piece_of(&h, extra), piece_of(&h, outline));
}

#[test]
fn a_whole_piece_is_aligned_once_and_keeps_its_shape() {
    let (mut h, outline, hole, beside) = sheet_with_a_piece();
    let apart = left_of(&h, hole) - left_of(&h, outline);
    h.state_mut().work.selection.shapes = vec![outline, hole, beside];
    h.state_mut().align_to_last_edge(crate::ui::drawing::types::Edge::Left, true);
    h.run();
    let target = left_of(&h, beside);
    assert!((left_of(&h, outline) - target).abs() < 1e-9, "the piece's own left side reaches it");
    assert!((left_of(&h, hole) - left_of(&h, outline) - apart).abs() < 1e-9, "the piece didn't change");
    assert!((target - 7.75).abs() < 1e-9, "the shape it's lined up with stays");
}

#[test]
fn a_shape_is_aligned_alone_to_another_of_its_piece() {
    let (mut h, outline, hole, _) = sheet_with_a_piece();
    let before = box_of(&h, outline);
    h.state_mut().work.selection.shapes = vec![hole, outline];
    h.state_mut().align_to_last_edge(crate::ui::drawing::types::Edge::Left, true);
    h.run();
    assert_eq!(box_of(&h, outline), before, "the outline stays");
    assert!((left_of(&h, hole) - before.0[0]).abs() < 1e-9);
}

#[test]
fn turning_or_flipping_a_shape_takes_its_piece_along_unless_adjusting() {
    let (mut h, outline, hole, _) = sheet_with_a_piece();
    // The hole, off to one side, then shows whether the piece turned around its own middle.
    h.state_mut().work.selection.adjust_piece = true;
    h.state_mut().work.selection.shapes = vec![hole];
    h.state_mut().work.translate_selected(0.5, 0.0);
    h.state_mut().work.selection.adjust_piece = false;
    h.run();
    let (lo, hi) = box_of(&h, outline);
    let middle = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    let centre = |h: &Harness<'static, App>, id: u64| {
        let (a, b) = box_of(h, id);
        [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]
    };
    let hole_at = centre(&h, hole);
    h.state_mut().work.selection.shapes = vec![hole];
    h.state_mut().turn_selected(90.0);
    h.run();
    let turned = centre(&h, hole);
    let (x, y) = (hole_at[0] - middle[0], hole_at[1] - middle[1]);
    assert!((turned[0] - (middle[0] - y)).abs() < 1e-6 && (turned[1] - (middle[1] + x)).abs() < 1e-6, "{turned:?}");
    assert!((centre(&h, outline)[0] - middle[0]).abs() < 1e-6, "the outline turned on the spot");
    // Flipping the same way, and it comes back.
    let before = centre(&h, hole);
    h.state_mut().mirror(true, None, false, false);
    h.run();
    assert!((centre(&h, hole)[0] - (2.0 * middle[0] - before[0])).abs() < 1e-6);
    h.state_mut().mirror(true, None, false, false);
    h.run();
    // With adjusting on, only the shape chosen turns.
    h.state_mut().work.selection.adjust_piece = true;
    let outline_before = box_of(&h, outline);
    let hole_before = centre(&h, hole);
    h.state_mut().turn_selected(45.0);
    h.run();
    assert_eq!(box_of(&h, outline), outline_before);
    assert!((centre(&h, hole)[0] - hole_before[0]).abs() < 1e-6, "on its own middle");
}

#[test]
fn a_mirrored_copy_of_a_hole_lands_across_its_piece_and_belongs_to_it() {
    let (mut h, outline, hole, _) = sheet_with_a_piece();
    h.state_mut().work.selection.adjust_piece = true;
    h.state_mut().work.selection.shapes = vec![hole];
    h.state_mut().work.translate_selected(0.5, 0.0);
    h.state_mut().work.selection.adjust_piece = false;
    let (lo, hi) = box_of(&h, outline);
    let (a, b) = box_of(&h, hole);
    h.state_mut().mirror(true, None, false, true);
    h.run();
    let copy = h.state().work.selection.shapes[0];
    assert_ne!(copy, hole);
    let (c, d) = box_of(&h, copy);
    assert!((c[0] - (lo[0] + hi[0] - b[0])).abs() < 1e-6 && (d[0] - (lo[0] + hi[0] - a[0])).abs() < 1e-6);
    let piece = |id: u64| h.state().work.doc.vectors.iter().find(|v| v.id() == id).unwrap().piece;
    assert_eq!(piece(copy), piece(outline));
}

#[test]
fn centring_one_shape_centres_its_piece() {
    let (mut h, outline, hole, _) = sheet_with_a_piece();
    h.state_mut().work.selection.adjust_piece = true;
    h.state_mut().work.selection.shapes = vec![hole];
    h.state_mut().work.translate_selected(0.5, 0.0);
    h.state_mut().work.selection.adjust_piece = false;
    h.state_mut().align_selected(Some(0), Some(0));
    h.run();
    let (lo, hi) = box_of(&h, outline);
    let job = h.state().work.doc.job.clone();
    assert!((lo[0] + hi[0] - job.width()).abs() < 1e-9 && (lo[1] + hi[1] - job.height()).abs() < 1e-9);
}

#[test]
fn what_is_made_from_a_piece_stays_in_it_and_one_shape_left_is_no_piece() {
    let (mut h, outline, hole, _) = sheet_with_a_piece();
    let piece = h.state().work.doc.vectors.iter().find(|v| v.id() == outline).unwrap().piece;
    let c = [3.0, 2.0];
    let third =
        h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle(c, 0.25))], Prim::Circle { c, r: 0.25 });
    h.state_mut().work.doc.vectors.put_in_piece(&[third], piece);
    h.state_mut().work.selection.shapes = vec![outline, third];
    h.state_mut().offset_selected(0.1, true, false);
    let offset = h.state().work.selection.shapes[0];
    assert_eq!(h.state().work.doc.vectors.iter().find(|v| v.id() == offset).unwrap().piece, piece);
    // Deleting all but one ends the piece.
    h.state_mut().work.selection.shapes = vec![outline, third, offset];
    h.state_mut().work.delete_selected();
    h.run();
    assert_eq!(h.state().work.doc.vectors.iter().find(|v| v.id() == hole).unwrap().piece, None);
    // And undo brings it all back.
    h.state_mut().do_undo();
    h.run();
    assert_eq!(h.state().work.doc.vectors.iter().find(|v| v.id() == hole).unwrap().piece, piece);
}

#[test]
fn a_double_click_selects_the_whole_piece_and_keys_work_too() {
    let (mut h, outline, hole, beside) = sheet_with_a_piece();
    h.state_mut().work.selection.shapes.clear();
    h.run();
    let (a, b) = box_of(&h, hole);
    let at = h.state().drawing.view2d.camera.to_screen([b[0], (a[1] + b[1]) / 2.0]);
    // The test's clock takes big steps, so a double click has to be allowed more time here. The
    // wait keeps the click on the button before out of it, or this would count as a triple click.
    h.ctx.options_mut(|o| o.input_options.max_double_click_delay = 3.0);
    for _ in 0..20 {
        h.step();
    }
    click_at(&mut h, at);
    assert_eq!(h.state().work.selection.shapes, [hole], "one click is one shape");
    click_at(&mut h, at);
    let mut got = h.state().work.selection.shapes.clone();
    got.sort_unstable();
    let mut want = vec![outline, hole];
    want.sort_unstable();
    assert_eq!(got, want);
    assert!(!got.contains(&beside) && h.state().handle_rects().is_empty());
    // A second click taking its time still changes between moving and resizing.
    h.ctx.options_mut(|o| o.input_options.max_double_click_delay = 0.0);
    h.state_mut().work.selection.shapes.clear();
    h.run();
    click_at(&mut h, at);
    assert_eq!(h.state().work.selection.shapes, [hole]);
    click_at(&mut h, at);
    assert_eq!(h.state().work.selection.shapes, [hole]);
    assert_eq!(h.state().handle_rects().len(), 8);
    // The keys.
    h.state_mut().work.selection.shapes = vec![hole];
    h.key_press_modifiers(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::G);
    h.run();
    assert_eq!(h.state().work.selection.shapes.len(), 2);
    h.key_press(egui::Key::D);
    h.run();
    assert!(h.state().work.selection.adjust_piece);
    h.key_press(egui::Key::D);
    h.run();
    assert!(!h.state().work.selection.adjust_piece);
    h.key_press_modifiers(egui::Modifiers::COMMAND | egui::Modifiers::ALT, egui::Key::G);
    h.run();
    assert!(h.state().work.doc.vectors.iter().all(|v| v.piece.is_none()));
    h.state_mut().work.selection.shapes = vec![outline, hole];
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::G);
    h.run();
    assert!(h.state().work.doc.vectors.iter().find(|v| v.id() == outline).unwrap().piece.is_some());
}

#[test]
fn pieces_are_named_and_listed_with_what_cuts_them() {
    let (mut h, outline, hole, _) = cut_piece();
    h.state_mut().layout.left_tab = crate::ui::app::LeftTab::Layers;
    h.run();
    h.get_by_label_contains("2 shapes. Toolpaths: ");
    click(&mut h, "Select Piece 1");
    let mut got = h.state().work.selection.shapes.clone();
    got.sort_unstable();
    let mut want = vec![outline, hole];
    want.sort_unstable();
    assert_eq!(got, want);
    // A copy is the next piece, the name is kept with the project, and goes with the piece.
    h.state_mut().copy_selected();
    h.state_mut().paste();
    h.run();
    let rows = h.state().work.doc.pieces().rows();
    assert_eq!(rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["Piece 1", "Piece 2"]);
    let first = rows[0].id;
    h.state_mut().work.doc.piece_names.insert(first, "Roue avant".into());
    h.run();
    h.get_by_label("Select Roue avant");
    let text = serde_json::to_string(&h.state().work.doc).unwrap();
    let back: crate::project::Doc = serde_json::from_str(&text).unwrap();
    assert_eq!(back.pieces().name(first), "Roue avant");
    click(&mut h, "Release Roue avant");
    assert_eq!(h.state().work.doc.pieces().rows().len(), 1);
    assert!(!h.state().work.doc.piece_names.contains_key(&first));
    // A project from before pieces had names still shows them.
    h.state_mut().work.doc.piece_names.clear();
    assert_eq!(h.state().work.doc.pieces().rows()[0].name, "Piece 1");
    assert_eq!(h.state().work.doc.pieces().next_name(), "Piece 2");
}

#[test]
fn a_piece_turns_as_one_from_the_handles() {
    let mut h = job_with_square([3.0, 3.0]);
    let first = h.state().work.doc.vectors[0].id();
    let second =
        h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([7.0, 3.0], 1.0, 1.0, 0.0))], Prim::Free);
    h.state_mut().work.selection.shapes = vec![first, second];
    h.state_mut().make_piece();
    h.state_mut().work.selection.shapes = vec![first];
    h.state_mut().work.selection.handles_on = Some(vec![first]);
    h.run();
    let other = |h: &Harness<'static, App>| h.state().work.doc.vectors.iter().find(|v| v.id() == second).unwrap().paths[0].pts[0];
    let before = other(&h);
    let c = h.state().drawing.view2d.camera.to_screen(h.state().work.rotation_centre().unwrap());
    let start = h.state().rotate_handles()[2];
    drag(&mut h, start, c + egui::vec2(start.y - c.y, c.x - start.x));
    assert!((other(&h)[0] - before[0]).abs() > 0.5, "the rest of the piece went round too");
}
