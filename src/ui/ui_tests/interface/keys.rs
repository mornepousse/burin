//! Keys: the shortcuts, changing them, the command search.

use super::*;

#[test]
fn the_keys_can_be_changed_from_the_preferences() {
    let mut h = job_with_square([5.0, 5.0]);
    let id = h.state().work.doc.vectors[0].id;
    h.state_mut().help.prefs.open = true;
    h.run();

    // Press a new key for Delete.
    h.state_mut().help.prefs.waiting = Some(Action::Delete);
    h.run();
    h.key_press(egui::Key::K);
    h.run();
    assert_eq!(h.state().help.prefs.waiting, None);
    assert_eq!(h.state().help.keys.text(Action::Delete), "K");

    // A key that's taken is refused and it says by what, and the list keeps waiting.
    h.state_mut().help.prefs.waiting = Some(Action::Delete);
    h.run();
    h.key_press(egui::Key::G);
    h.run();
    assert!(h.state().help.prefs.note.contains("Group"), "{}", h.state().help.prefs.note);
    assert_eq!(h.state().help.keys.text(Action::Delete), "K");
    assert_eq!(h.state().help.prefs.waiting, Some(Action::Delete));

    // So is one with a use of its own, and Escape gives up.
    h.key_press(egui::Key::Space);
    h.run();
    assert!(h.state().help.prefs.note.contains("own use"), "{}", h.state().help.prefs.note);
    h.key_press(egui::Key::Escape);
    h.run();
    assert_eq!(h.state().help.prefs.waiting, None);
    assert_eq!(h.state().help.keys.text(Action::Delete), "K");

    // While the window is open, keys do nothing to the drawing.
    h.key_press(egui::Key::K);
    h.run();
    assert_eq!(h.state().work.doc.vectors.len(), 1);

    // Afterwards the new key works, and the old one doesn't.
    h.state_mut().help.prefs.open = false;
    h.state_mut().work.selection.shapes = vec![id];
    h.run();
    h.key_press(egui::Key::Delete);
    h.run();
    assert_eq!(h.state().work.doc.vectors.len(), 1, "that's not the key any more");
    h.key_press(egui::Key::K);
    h.run();
    assert!(h.state().work.doc.vectors.is_empty());

    // The second Delete key is still there until it's removed too, and the defaults come back.
    h.state_mut().help.prefs.open = true;
    h.run();
    click(&mut h, "Restore Default Keys");
    assert_eq!(h.state().help.keys, crate::ui::keys::Keys::default());
}

#[test]
fn a_key_can_be_chosen_by_clicking_its_button() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().help.prefs.open = true;
    h.run();
    click(&mut h, "Ctrl+S");
    assert_eq!(h.state().help.prefs.waiting, Some(Action::Save));
    h.key_press_modifiers(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::K);
    h.run();
    assert_eq!(h.state().help.keys.text(Action::Save), "Ctrl+Shift+K");
}

#[test]
fn the_first_keys_open_the_tools_and_views() {
    let mut h = job_with_square([1.0, 1.0]);
    let id = h.state().work.doc.vectors[0].id;
    let form = |h: &Harness<'static, App>| match &h.state().drawing.in_hand.form {
        LeftForm::Xform(f) => Some(f.kind),
        _ => None,
    };
    for (key, kind) in
        [(Key::M, Xform::Move), (Key::T, Xform::Scale), (Key::R, Xform::Rotate), (Key::J, Xform::Join), (Key::F10, Xform::Align)]
    {
        h.key_press(key);
        h.run();
        assert_eq!(form(&h), Some(kind), "{key:?}");
    }
    h.key_press(Key::Escape);
    h.run();
    h.state_mut().work.selection.shapes = vec![id];
    h.run();

    // F9 puts the selection in the middle of the material.
    h.key_press(Key::F9);
    h.run();
    let (lo, hi) = crate::geom::bbox(&h.state().work.doc.vectors[0].paths).unwrap();
    let job = h.state().work.doc.job.clone();
    assert!((lo[0] + hi[0] - job.width).abs() < 1e-9 && (lo[1] + hi[1] - job.height).abs() < 1e-9);

    // N goes to editing points and back.
    h.key_press(Key::N);
    h.run();
    assert!(h.state().drawing.in_hand.tool == Tool2::Nodes);
    h.key_press(Key::N);
    h.run();
    assert!(h.state().drawing.in_hand.tool == Tool2::Select);

    // The tabs and views.
    h.key_press_modifiers(Modifiers::COMMAND, Key::L);
    h.run();
    assert!(h.state().layout.left_tab == LeftTab::Layers);
    h.key_press(Key::F8);
    h.run();
    assert!(h.state().layout.left_tab == LeftTab::Modeling);
    h.key_press_modifiers(Modifiers::COMMAND, Key::D);
    h.run();
    assert!(h.state().layout.left_tab == LeftTab::Drawing);
    h.key_press(Key::F3);
    h.run();
    assert!(h.state().layout.view3d);
    h.key_press(Key::F2);
    h.run();
    assert!(!h.state().layout.view3d);
    let open = h.state().layout.left_open;
    h.key_press(Key::F11);
    h.run();
    assert_ne!(h.state().layout.left_open, open);
}

#[test]
fn letters_start_the_drawing_tools() {
    let mut h = job_with_square([1.0, 1.0]);
    for (key, kind) in [
        (egui::Key::L, DrawKind::Polyline),
        (egui::Key::C, DrawKind::Circle),
        (egui::Key::E, DrawKind::Ellipse),
        (egui::Key::Q, DrawKind::Rect),
        (egui::Key::P, DrawKind::Polygon),
        (egui::Key::I, DrawKind::Star),
        (egui::Key::A, DrawKind::Arc),
        (egui::Key::B, DrawKind::Curve),
        (egui::Key::S, DrawKind::Spiral),
        (egui::Key::X, DrawKind::Text),
    ] {
        h.key_press(key);
        h.run();
        assert!(matches!(&h.state().drawing.in_hand.form, LeftForm::Draw(f) if f.kind == kind), "{key:?}");
    }
    // With Ctrl, they stay what they were: Ctrl+A selects everything, and doesn't draw an arc.
    h.key_press(egui::Key::Escape);
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run();
    assert!(matches!(h.state().drawing.in_hand.form, LeftForm::None));
    assert_eq!(h.state().work.selection.shapes.len(), h.state().work.doc.vectors.len());
}

/// Page Up puts the 2D and 3D views side by side, Page Down one above the other, the view in
/// use first; the same key again goes back to one view, and a click in the other view uses it.
#[test]
fn page_keys_show_both_views_at_once() {
    let mut h = job_with_square([5.0, 5.0]);
    h.run();
    let whole = h.state().layout.view_rect;
    h.key_press(egui::Key::PageUp);
    h.run();
    h.run();
    assert_eq!(h.state().layout.tiled, Some(Tiling::SideBySide));
    let left = h.state().layout.view_rect;
    assert!(left.width() < whole.width() * 0.6, "{left:?} {whole:?}");
    assert!((left.height() - whole.height()).abs() < 1.0);
    // The square is still drawn where the 2D view says it is, inside the left half.
    let at = h.state().drawing.view2d.camera.to_screen([5.0, 5.0]);
    assert!(left.contains(at), "{at:?} {left:?}");
    // A click in the right half makes the 3D view the one in use.
    click_at(&mut h, egui::pos2(whole.right() - 40.0, whole.center().y));
    assert!(h.state().layout.view3d);
    h.key_press(egui::Key::PageDown);
    h.run();
    assert_eq!(h.state().layout.tiled, Some(Tiling::Stacked));
    let top = h.state().layout.view_rect;
    assert!(top.height() < whole.height() * 0.6 && top.top() < whole.center().y, "the 3D view in use goes on top: {top:?}");
    h.key_press(egui::Key::PageDown);
    h.run();
    assert_eq!(h.state().layout.tiled, None);
}

/// Space opens the last drawing form again.
#[test]
fn space_opens_the_last_drawing_form_again() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().work.selection.shapes.clear();
    h.run();
    h.key_press(egui::Key::Space);
    h.run();
    assert!(matches!(h.state().drawing.in_hand.form, LeftForm::None), "nothing drawn yet: nothing to open");
    h.state_mut().start_draw(crate::project::DrawKind::Star);
    h.run();
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(matches!(h.state().drawing.in_hand.form, LeftForm::None));
    h.key_press(egui::Key::Space);
    h.run();
    assert!(matches!(&h.state().drawing.in_hand.form, LeftForm::Draw(f) if f.kind == crate::project::DrawKind::Star));
}

/// `=` turns the Multi-Sided View on and off, only in a two-sided job, and Preview All Sides
/// leaves it on.
#[test]
fn equals_toggles_the_multi_sided_view() {
    let mut h = job_with_square([5.0, 5.0]);
    h.key_press(egui::Key::Equals);
    h.run();
    assert!(!h.state().model3d.view.carve.multi_sided, "a one-sided job has no other side");
    h.state_mut().work.doc.job.two_sided = true;
    h.key_press(egui::Key::Equals);
    h.run();
    assert!(h.state().model3d.view.carve.multi_sided);
    h.key_press(egui::Key::Equals);
    h.run();
    assert!(!h.state().model3d.view.carve.multi_sided);
    let mut op = crate::cam::toolpath::blank_op(
        crate::cam::toolpath::OpKind::Profile,
        "p".into(),
        crate::cam::toolpath::default_tools()[0].clone(),
        0.5,
        Vec::new(),
    );
    op.tool.dia = 0.5;
    h.state_mut().work.doc.toolpaths.push(crate::project::Toolpath {
        group: None,
        op,
        visible: true,
        color: [0, 0, 0],
        moves: Default::default(),
        kept_moves: None,
        kept_steps: None,
        face: 1,
        sheet: 0,
    });
    h.state_mut().preview_all_sides();
    assert!(h.state().model3d.view.carve.multi_sided);
}

#[test]
fn the_command_search_finds_and_does_a_command() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::K);
    h.run();
    assert!(h.state().help.palette.open, "Ctrl+K opens it");
    h.state_mut().help.palette.query = "circle".into();
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    h.run();
    assert!(!h.state().help.palette.open, "closed once done");
    assert!(
        matches!(h.state().drawing.in_hand.form, LeftForm::Draw(_)),
        "the circle form is open: {:?}",
        std::mem::discriminant(&h.state().drawing.in_hand.form)
    );
}

/// The person's request: in the material window, Tab goes to the next box with all of it chosen,
/// so typing replaces it.
#[test]
fn tab_goes_to_the_next_box_with_its_number_chosen() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().open_job_setup();
    h.run();
    let boxes: Vec<egui::Rect> = h.get_all_by_role(egui::accesskit::Role::TextInput).map(|n| n.rect()).collect();
    assert!(boxes.len() >= 2);
    click_at(&mut h, boxes[0].center());
    let before = (h.state().work.doc.job.width, h.state().work.doc.job.height, h.state().work.doc.job.thickness);
    h.key_press(egui::Key::Tab);
    h.run();
    h.event(egui::Event::Text("77".into()));
    h.run();
    let after = (h.state().work.doc.job.width, h.state().work.doc.job.height, h.state().work.doc.job.thickness);
    // One of the next boxes now holds exactly 77: what was there was replaced, not added to.
    assert!(after != before, "{before:?} {after:?}");
    assert!([after.0, after.1, after.2].contains(&77.0), "{after:?}");
}
