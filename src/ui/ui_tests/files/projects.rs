//! Projects: starting, opening, saving, leaving, notes.

use super::*;

#[test]
fn from_start_screen_to_a_carved_ring() {
    let mut h = harness();
    assert_eq!(h.state().layout.screen, Screen::Start);
    click(&mut h, "Start a new project");
    assert!(matches!(h.state().drawing.in_hand.form, LeftForm::Job { .. }));
    click(&mut h, "OK");
    assert!(matches!(h.state().drawing.in_hand.form, LeftForm::None));

    // Draw a circle by dragging on the sheet.
    click(&mut h, "Draw circle");
    assert!(matches!(h.state().drawing.in_hand.form, LeftForm::Draw(_)));
    let (from, to) = {
        let a = h.state();
        (a.drawing.view2d.camera.to_screen([5.0, 5.0]), a.drawing.view2d.camera.to_screen([6.0, 5.0]))
    };
    drag(&mut h, from, to);
    {
        let a = h.state();
        assert_eq!(a.work.doc.vectors.len(), 1);
        let Prim::Circle { c, r } = a.work.doc.vectors[0].prim() else { panic!("a circle was drawn") };
        assert!((c[0] - 5.0).abs() < 0.03 && (c[1] - 5.0).abs() < 0.03, "centre {c:?}");
        assert!((r - 1.0).abs() < 0.03, "radius {r}");
        assert_eq!(a.work.selection.shapes.len(), 1);
    }
    click(&mut h, "Close");
    assert!(matches!(h.state().drawing.in_hand.form, LeftForm::None));

    // Open the toolpaths panel and make a profile.
    h.get_all_by_label("Toolpaths").last().expect("the side tab").click();
    h.run();
    assert!(h.state().machining.right_open);
    click(&mut h, "Profile toolpath");
    assert!(matches!(h.state().machining.right, RightMode::Op { .. }));
    click(&mut h, "Calculate");
    assert_eq!(h.state().work.doc.toolpaths.len(), 1);
    assert!(!h.state().layout.view3d, "calculating stays in the 2D view");
    assert!(matches!(h.state().machining.right, RightMode::List));
    click(&mut h, "Preview toolpaths");
    assert!(h.state().layout.view3d);
    assert!(matches!(h.state().machining.right, RightMode::Preview));

    // Preview it: the disc inside the ring stays, the ring goes through.
    click(&mut h, "Selected");
    h.get_by_label("Carve it").click();
    h.run_steps(3);
    assert!(h.state().model3d.view.carve.anim.playing, "the preview animates");
    click(&mut h, "Go to end");
    {
        let sim = h.state().model3d.view.carve.sim.as_ref().expect("preview ran");
        assert!(sim.grid.sample(6.125, 5.0) <= -0.49, "cut through");
        assert_eq!(sim.grid.sample(5.0, 5.0), 0.0);
    }
    click(&mut h, "Start over");
    assert!(h.state().model3d.view.carve.sim.is_none());
}

#[test]
fn tabs_clipart_and_layers_work() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    click(&mut h, "Library");
    click(&mut h, "Heart");
    assert_eq!(h.state().work.doc.vectors.len(), 1);
    click(&mut h, "Layers");
    click(&mut h, "Add New Layer...");
    assert_eq!(h.state().work.doc.layers.len(), 2);
    assert_eq!(h.state().work.doc.active_layer, 1);
}

#[test]
fn cancel_on_a_new_file_returns_to_the_start_screen() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "Cancel");
    assert_eq!(h.state().layout.screen, Screen::Start);
}

#[test]
fn a_crv3d_project_says_what_did_not_come_in() {
    let dir = scratch_folder("crv3d-said");
    let file = dir.join("odd.crv3d");
    // In inches, and cut on a rotary axis.
    let mut size = material([0.0, 0.0, -1.0], [12.0, 8.0, 0.0], 0);
    size[4] = 0;
    for number in [0u32, 2, 0] {
        size.extend(number.to_le_bytes());
    }
    std::fs::write(&file, crate::import::crv3d::tests::sample_compound(&size, &sample())).unwrap();
    let mut h = harness();
    h.state_mut().open_path(file).unwrap();
    h.run();
    for said in ["counts in inches", "rotary job"] {
        assert_eq!(h.query_all_by_label_contains(said).count(), 1, "{said}");
    }
    // Another job has nothing to say.
    h.state_mut().load_sample();
    h.run();
    assert_eq!(h.query_all_by_label("About the import").count(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_crv3d_project_opens_as_a_new_job() {
    let dir = std::env::temp_dir().join(format!("burin-crv3d-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("sample.crv3d");
    std::fs::write(&file, crate::import::crv3d::tests::sample_compound(&material([0.0, -200.0, -13.0], [300.0, 0.0, 0.0], 3), &sample()))
        .unwrap();
    let mut h = harness();
    h.state_mut().open_path(file.clone()).unwrap();
    h.run();
    std::fs::remove_dir_all(&dir).unwrap();
    let a = h.state();
    assert_eq!(a.layout.screen, Screen::Work);
    let j = &a.work.doc.job;
    assert_eq!((j.width(), j.height(), j.thickness()), (300.0, 200.0, 13.0));
    assert_eq!(j.units, crate::project::Units::Mm);
    assert_eq!(j.datum, Datum::TopLeft);
    assert!(!j.use_offset(), "the file's zero is the top left corner");
    assert!(!j.z_on_bed);
    assert_eq!(j.origin(), [0.0, 200.0]);
    assert_eq!(a.work.doc.vectors.len(), 3);
    assert_eq!(a.work.doc.layers.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["per\u{e7}age", "courbes"]);
    assert_eq!(a.work.doc.layers[0].color, [255, 0, 0]);
    assert_eq!(a.work.doc.vectors.iter().map(|v| v.layer).collect::<Vec<_>>(), [0, 0, 1]);
    // On the sheet, measured from its bottom left, and the same distance from the machine's zero.
    let (lo, hi) = crate::geom::bbox(&a.work.doc.vectors[0].paths).unwrap();
    assert_eq!((lo, hi), ([10.0, 140.0], [110.0, 190.0]));
    assert_eq!([lo[0] - j.origin()[0], hi[1] - j.origin()[1]], [10.0, -10.0], "as in the file");
    assert!(a.work.path.is_none(), "saving won't overwrite the file it came from");
    assert!(a.work.notices.status.contains("3 shapes on 2 layers, 0 toolpaths"), "{}", a.work.notices.status);
    // Circles are recognised, so the circle tool can edit them.
    assert!(crate::geom::as_circle(&a.work.doc.vectors[1].paths[0]).is_some());
}

#[test]
fn opening_a_project_brings_its_toolpaths_with_their_tool_settings_and_moves() {
    let a = opened_with_toolpath("tp");
    assert_eq!(a.work.doc.toolpaths.len(), 1);
    assert!(a.work.notices.status.contains("1 toolpath."), "{}", a.work.notices.status);
    assert!(a.machining.right_open, "the list is shown");
    let t = &a.work.doc.toolpaths[0];
    assert_eq!(t.op.name, "Contour \u{e9}");
    assert_eq!(t.op.kind, OpKind::Profile);
    assert_eq!(t.op.side, Side::Outside);
    assert_eq!((t.op.start_depth, t.op.cut_depth, t.op.allowance, t.op.dwell), (0.0, 6.0, 0.25, 1.5));
    let tool = &t.op.tool;
    assert_eq!((tool.name.as_str(), tool.dia, tool.feed, tool.plunge, tool.rpm, tool.number), ("Fraise 3", 3.0, 800.0, 200.0, 18000.0, 3));
    assert!((tool.stepover - 0.4).abs() < 1e-9, "a share of the diameter here: {}", tool.stepover);
    assert_eq!((a.work.doc.machine.safe_z(), a.work.doc.machine.plunge_gap()), (15.0, 2.0));
    // Moves sit on the sheet like the shapes do: 200 up from the file's Y.
    assert_eq!(a.work.doc.machine_on_job().home(), [0.0, 200.0, 20.0]);
    assert_eq!(a.work.doc.machine.home(), [0.0, 0.0, 20.0], "measured from the zero, at the sheet's top left here");
    assert_eq!(t.moves()[0], toolpath::Move { p: [0.0, 200.0, 20.0], rapid: true, join: false });
    assert_eq!(t.moves()[1], toolpath::Move { p: [10.0, 190.0, 15.0], rapid: true, join: false });
    // It comes down fast to just above the material, then slowly.
    assert_eq!(t.moves()[2], toolpath::Move { p: [10.0, 190.0, 2.0], rapid: true, join: false });
    assert_eq!(t.moves()[3], toolpath::Move { p: [10.0, 190.0, -6.0], rapid: false, join: false });
    // It knows which shapes it was made from.
    assert_eq!(t.op.source.len(), 1);
    assert!(!t.op.paths.is_empty());
}

#[test]
fn its_moves_stay_exact_through_saving_until_the_toolpath_is_calculated_here() {
    let a = opened_with_toolpath("tp-save");
    let dir = std::env::temp_dir().join(format!("burin-tp-reopen-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("copie.burin");
    let mut a = a;
    a.save_to(file.clone()).unwrap();
    let mut b = App::for_tests();
    b.open_path(file).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(b.work.doc.toolpaths[0].moves(), a.work.doc.toolpaths[0].moves());
    assert!(b.work.doc.toolpaths[0].kept_steps().is_some());
    // Changing the shape it was made from works it out here instead.
    let id = b.work.doc.toolpaths[0].op.source[0];
    if let Some(v) = b.work.doc.vectors.iter_mut().find(|v| v.id() == id) {
        for q in v.paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
            q[0] += 5.0;
        }
    }
    b.recalculate_all();
    assert!(b.work.doc.toolpaths[0].kept_moves().is_none() && b.work.doc.toolpaths[0].kept_steps().is_none());
}

#[test]
fn a_toolpath_from_a_project_file_follows_its_shape_and_keeps_its_settings() {
    let mut a = opened_with_toolpath("tp-follow");
    a.work.doc.toolpaths[0].op.climb = false;
    let saved = a.work.doc.toolpaths[0].moves().clone();
    // Nothing changed: its moves stay exactly as they came, even when asked to recalculate.
    a.recalculate_all();
    a.recalculate_all();
    assert!(std::sync::Arc::ptr_eq(&saved, a.work.doc.toolpaths[0].moves()) || saved == *a.work.doc.toolpaths[0].moves());
    assert!(a.work.notices.status.contains("kept as saved"), "{}", a.work.notices.status);
    let id = a.work.doc.toolpaths[0].op.source[0];
    for q in a.work.doc.vectors.iter_mut().filter(|v| v.id() == id).flat_map(|v| v.paths.iter_mut()).flat_map(|p| p.pts.iter_mut()) {
        q[0] += 5.0;
    }
    a.recalculate_all();
    let t = &a.work.doc.toolpaths[0];
    assert!(t.kept_moves().is_none(), "worked out again");
    assert_ne!(saved, *t.moves());
    assert!(!t.op.climb, "with the file's own settings");
}

#[test]
fn a_new_job_starts_in_millimetres_with_mm_tools() {
    let mut h = harness();
    h.state_mut().files.metric_by_default = true;
    h.run();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let j = &h.state().work.doc.job;
    assert_eq!((j.units, j.width(), j.height(), j.thickness()), (Units::Mm, 600.0, 400.0, 18.0));
    assert!((h.state().work.doc.machine.safe_z() - 15.0).abs() < 1e-9);
    h.state_mut().work.selection.shapes.clear();
    h.get_all_by_label("Toolpaths").last().unwrap().click();
    h.run();
    click(&mut h, "Profile toolpath");
    let RightMode::Op { op, .. } = &h.state().machining.right else { panic!() };
    assert!(op.tool.metric, "{}", op.tool.label());
    assert_eq!(op.cut_depth, 18.0);
    // Still a choice: inches are one click away and convert.
}

#[test]
fn the_sample_opens_in_millimetres_too() {
    let mut a = App::for_tests();
    a.files.metric_by_default = true;
    a.load_sample();
    assert_eq!(a.work.doc.job.units, Units::Mm);
    assert!((a.work.doc.job.width() - 254.0).abs() < 1e-6);
    assert!(a.work.doc.toolpaths.iter().all(|t| t.op.tool.metric));
}

#[test]
fn leaving_unsaved_work_asks_first() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    // A new job with nothing in it has nothing to lose.
    h.state_mut().leave_for(Leave::New);
    assert_eq!(h.state().files.leave, None);

    let id = h
        .state_mut()
        .work
        .doc
        .add_vector(vec![crate::geom::Path::closed(crate::geom::circle([3.0, 3.0], 1.0))], Prim::Circle { c: [3.0, 3.0], r: 1.0 });
    h.state_mut().work.checkpoint();
    assert!(h.state().work.has_unsaved_work());
    // Back to the first screen drops it (a new project would keep it in a tab).
    h.state_mut().leave_for(Leave::ToStart);
    h.run();
    assert_eq!(h.state().files.leave, Some(Leave::ToStart));
    // A form behind it may have its own: the window on top is the last one.
    h.get_all_by_label("Cancel").last().unwrap().click();
    h.run();
    assert_eq!(h.state().files.leave, None);
    assert!(h.state().work.doc.vectors.iter().any(|v| v.id() == id), "cancel keeps it");

    h.state_mut().leave_for(Leave::ToStart);
    h.run();
    click(&mut h, "Don't Save");
    h.run();
    assert!(h.state().work.doc.vectors.is_empty(), "the person chose to drop it");
    assert!(!h.state().work.has_unsaved_work());
}

#[test]
fn a_project_saved_over_itself_is_whole_and_leaves_nothing_beside_it() {
    let dir = std::env::temp_dir().join(format!("burin-save-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("one.burin");
    let mut a = App::for_tests();
    a.load_sample();
    a.save_to(file.clone()).unwrap();
    a.save_to(file.clone()).unwrap();
    let names: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name()).collect();
    assert_eq!(names.len(), 1, "{names:?}");
    let mut b = App::for_tests();
    b.open_path(file).unwrap();
    assert_eq!(b.work.doc.vectors.len(), a.work.doc.vectors.len());
    // Somewhere it can't be written is said, and the work still counts as unsaved.
    a.work.dirty = true;
    assert!(a.save_to(dir.join("missing").join("two.burin")).is_err());
    assert!(a.work.dirty);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_piece_is_saved_with_the_project() {
    let (h, outline, hole, _) = sheet_with_a_piece();
    let text = serde_json::to_string(&h.state().work.doc).unwrap();
    let back: crate::project::Doc = serde_json::from_str(&text).unwrap();
    let piece = |id: u64| back.vectors.iter().find(|v| v.id() == id).unwrap().piece;
    assert!(piece(outline).is_some());
    assert_eq!(piece(outline), piece(hole));
}

#[test]
fn a_project_dropped_on_the_window_opens() {
    let dir = scratch_folder("dropped");
    let mut h = job_with_square([3.0, 3.0]);
    let saved = dir.join("wheel.burin");
    h.state_mut().save_to(saved.clone()).unwrap();

    let mut other = harness();
    other.input_mut().dropped_files.push(std::sync::Arc::new(DroppedForTest(saved.clone())));
    other.run();
    assert_eq!(other.state().work.doc.vectors.len(), 1);
    assert_eq!(other.state().work.path.as_ref(), Some(&saved));

    let mut wrong = harness();
    wrong.input_mut().dropped_files.push(std::sync::Arc::new(DroppedForTest(dir.join("picture.png"))));
    wrong.run();
    assert!(wrong.state().work.notices.message.as_ref().unwrap().contains("picture.png"));

    // Work not saved isn't lost: it stays in its tab, and the file opens beside it.
    let mut busy = job_with_square([3.0, 3.0]);
    busy.state_mut().work.dirty = true;
    busy.input_mut().dropped_files.push(std::sync::Arc::new(DroppedForTest(saved.clone())));
    busy.run();
    assert!(busy.state().files.leave.is_none());
    assert_eq!(busy.state().work.path.as_ref(), Some(&saved));
    assert_eq!(busy.state().files.open.count(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn notes_stay_with_the_job_and_go_on_its_sheet() {
    let mut h = job_with_square([3.0, 3.0]);
    h.state_mut().work.doc.notes = "Screw down <well> first".into();
    let text = serde_json::to_string(&h.state().work.doc).unwrap();
    assert!(serde_json::from_str::<crate::project::Doc>(&text).unwrap().notes.contains("well"));
    assert!(h.state().job_sheet_html("x").contains("Screw down &lt;well&gt; first"));
    h.state_mut().work.doc.notes.clear();
    assert!(!h.state().job_sheet_html("x").contains("<h2>Notes</h2>"));
    h.state_mut().files.notes_open = true;
    h.run();
    h.get_by_label("Saved with the job, printed on its job sheet, and written where a post processor asks for them. Start with a dot to see them each time the job opens.");
}

#[test]
fn notes_starting_with_a_dot_open_with_the_job() {
    let dir = scratch_folder("dot");
    let mut h = job_with_square([3.0, 3.0]);
    let file = dir.join("job.burin");
    h.state_mut().work.doc.notes = "Plain notes".into();
    h.state_mut().save_to(file.clone()).unwrap();
    let mut other = harness();
    other.state_mut().open_path(file.clone()).unwrap();
    assert!(!other.state().files.notes_open);
    h.state_mut().work.doc.notes = ".Read me first".into();
    h.state_mut().save_to(file.clone()).unwrap();
    other.state_mut().open_path(file).unwrap();
    assert!(other.state().files.notes_open);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_picked_in_the_web_version_opens_by_its_kind() {
    let dir = std::env::temp_dir().join(format!("burin-picked-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut h = job_with_square([3.0, 3.0]);
    let before = h.state().work.doc.toolpaths.len();
    let machine = dir.join("other.nc");
    std::fs::write(&machine, "G21\nG0 X1 Y1 Z2\nG1 Z-1\nG1 X5\nG0 Z2\n").unwrap();
    h.state_mut().open_picked(machine);
    h.run();
    assert_eq!(h.state().work.doc.toolpaths.len(), before + 1, "a machine file becomes a toolpath");
    assert!(h.state().work.doc.toolpaths.last().unwrap().op.imported);

    let shapes = h.state().work.doc.vectors.len();
    let drawing = dir.join("shape.svg");
    std::fs::write(&drawing, r#"<svg xmlns="http://www.w3.org/2000/svg" width="10mm" height="10mm" viewBox="0 0 10 10"><rect x="1" y="1" width="4" height="4"/></svg>"#).unwrap();
    h.state_mut().open_picked(drawing);
    h.run();
    assert!(h.state().work.doc.vectors.len() > shapes, "a drawing adds its shapes");

    h.state_mut().open_picked(dir.join("notes.odt"));
    assert!(h.state().work.notices.message.as_ref().is_some_and(|m| m.contains("notes.odt")), "anything else is explained");
    let _ = std::fs::remove_dir_all(&dir);
    const { assert!(!crate::platform::WEB) };
    assert!(crate::platform::threads(true) >= 1);
}

#[test]
fn the_version_shows_on_the_start_screen_and_in_about() {
    let version = env!("CARGO_PKG_VERSION");
    let mut h = harness();
    h.run();
    h.get_by_label_contains(&format!("Version {version}"));
    h.state_mut().help.about_open = true;
    h.run();
    h.get_by_label_contains(&format!("Burin {version} (OpenGL)"));
    h.get_by_label_contains("GNU GPL");
}

/// In the web version, a chosen file is opened on the frame after the note saying so is drawn.
#[test]
fn a_chosen_file_is_opened_after_the_note() {
    let mut h = harness();
    h.run();
    h.state_mut().files.web_opening.push(std::path::PathBuf::from("/nowhere/plaque.crv3d"));
    h.step();
    h.step();
    h.get_by_label("Opening plaque.crv3d...");
    assert_eq!(h.state().files.web_opening.len(), 1, "not opened before the note is seen");
    // The bottom line says so too, as long as it lasts: the person's wish, a sign that it isn't stuck.
    assert_eq!(h.state().files.busy().as_deref(), Some("Opening plaque.crv3d..."));
    h.step();
    h.step();
    assert!(h.state().files.web_opening.is_empty(), "taken to be opened");
    assert!(h.state().files.busy().is_none(), "nothing more is waited for");
}

/// Opening the sample starts afresh: a change undone in the project before can't be redone into it.
#[test]
fn opening_the_sample_leaves_nothing_to_redo_from_before() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().work.checkpoint();
    h.state_mut().work.doc.vectors.clear();
    h.state_mut().do_undo();
    assert_eq!(h.state().work.redo.len(), 1);
    h.state_mut().load_sample();
    assert!(h.state().work.redo.is_empty() && h.state().work.undo.is_empty());
}

#[test]
fn a_second_project_opens_beside_the_first_in_tabs() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().work.dirty = true;
    // A new project: the first isn't asked about, it stays in its tab.
    h.state_mut().leave_for(Leave::New);
    h.run();
    assert!(h.state().files.leave.is_none(), "nothing asked");
    assert!(h.state().work.doc.vectors.is_empty());
    // Both tabs are there; the first, with its changes, comes back with a click.
    click(&mut h, "New project •");
    assert_eq!(h.state().work.doc.vectors.len(), 1);
    // Its cross asks about its changes before closing it.
    h.get_all_by_label("×").next().unwrap().click();
    h.run();
    assert_eq!(h.state().files.leave, Some(Leave::CloseTab));
}
