//! Files: projects, imports, saving, backups, crash reports and machine set-up.

use super::*;

#[test]
fn from_start_screen_to_a_carved_ring() {
    let mut h = harness();
    assert_eq!(h.state().screen, Screen::Start);
    click(&mut h, "Start a new project");
    assert!(matches!(h.state().left, LeftForm::Job { .. }));
    click(&mut h, "OK");
    assert!(matches!(h.state().left, LeftForm::None));

    // Draw a circle by dragging on the sheet.
    click(&mut h, "Draw circle");
    assert!(matches!(h.state().left, LeftForm::Draw(_)));
    let (from, to) = {
        let a = h.state();
        (a.to_screen([5.0, 5.0]), a.to_screen([6.0, 5.0]))
    };
    drag(&mut h, from, to);
    {
        let a = h.state();
        assert_eq!(a.doc.vectors.len(), 1);
        let Prim::Circle { c, r } = a.doc.vectors[0].prim else { panic!("a circle was drawn") };
        assert!((c[0] - 5.0).abs() < 0.03 && (c[1] - 5.0).abs() < 0.03, "centre {c:?}");
        assert!((r - 1.0).abs() < 0.03, "radius {r}");
        assert_eq!(a.selected.len(), 1);
    }
    click(&mut h, "Close");
    assert!(matches!(h.state().left, LeftForm::None));

    // Open the toolpaths panel and make a profile.
    h.get_all_by_label("Toolpaths").last().expect("the side tab").click();
    h.run();
    assert!(h.state().right_open);
    click(&mut h, "Profile toolpath");
    assert!(matches!(h.state().right, RightMode::Op { .. }));
    click(&mut h, "Calculate");
    assert_eq!(h.state().doc.toolpaths.len(), 1);
    assert!(h.state().view3d, "calculating goes to the 3D view");
    assert!(matches!(h.state().right, RightMode::Preview));

    // Preview it: the disc inside the ring stays, the ring goes through.
    click(&mut h, "Selected");
    h.get_by_label("Carve it").click();
    h.run_steps(3);
    assert!(h.state().carve.anim.playing, "the preview animates");
    click(&mut h, "Go to end");
    {
        let sim = h.state().carve.sim.as_ref().expect("preview ran");
        assert!(sim.grid.sample(6.125, 5.0) <= -0.49, "cut through");
        assert_eq!(sim.grid.sample(5.0, 5.0), 0.0);
    }
    click(&mut h, "Start over");
    assert!(h.state().carve.sim.is_none());
}

#[test]
fn tabs_clipart_and_layers_work() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    click(&mut h, "Library");
    click(&mut h, "Heart");
    assert_eq!(h.state().doc.vectors.len(), 1);
    click(&mut h, "Layers");
    click(&mut h, "Add New Layer ...");
    assert_eq!(h.state().doc.layers.len(), 2);
    assert_eq!(h.state().doc.active_layer, 1);
}

#[test]
fn cancel_on_a_new_file_returns_to_the_start_screen() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "Cancel");
    assert_eq!(h.state().screen, Screen::Start);
}

#[test]
fn tools_can_be_kept_in_a_group_of_their_own() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().right_open = true;
    h.run();
    click(&mut h, "Profile toolpath");
    click(&mut h, "Change...");
    click(&mut h, "End Mill (0.5 inch)");
    click(&mut h, "New Group");
    // The name starts as "New Group"; Apply puts the chosen tool in it.
    h.get_all_by_value("New Group").next().unwrap().focus();
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.get_all_by_value("New Group").next().unwrap().type_text("Roughing");
    h.run();
    click(&mut h, "Apply");
    // An empty group at first, as New Group makes; tools are dragged onto it.
    assert!(h.query_by_label("Roughing").is_some(), "shown as a folder of its own");
    let tools = h.state().tool_list.edit.clone().unwrap();
    assert!(tools.iter().all(|t| t.group.is_empty()), "nothing in it yet");
    let from = h.get_all_by_label("End Mill (0.5 inch)").map(|n| n.rect().center()).min_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
    let to = h.get_all_by_label("Roughing").map(|n| n.rect().center()).min_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
    drag(&mut h, from, to);
    let tools = h.state().tool_list.edit.clone().unwrap();
    assert_eq!(tools.iter().find(|t| t.label() == "End Mill (0.5 inch)").unwrap().group, "Roughing");
    // Dragged onto the group's folder, another tool joins it.
    let from = h.get_all_by_label("End Mill (0.25 inch)").map(|n| n.rect().center()).min_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
    let to = h.get_all_by_label("Roughing").map(|n| n.rect().center()).min_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
    drag(&mut h, from, to);
    let tools = h.state().tool_list.edit.clone().unwrap();
    assert_eq!(tools.iter().find(|t| t.label() == "End Mill (0.25 inch)").unwrap().group, "Roughing", "dragged in");
    // And dragged back onto the units' folder, it leaves.
    let from = h.get_all_by_label("End Mill (0.25 inch)").map(|n| n.rect().center()).min_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
    let to = h.get_by_label("Imperial Tools").rect().center();
    drag(&mut h, from, to);
    let tools = h.state().tool_list.edit.clone().unwrap();
    assert_eq!(tools.iter().find(|t| t.label() == "End Mill (0.25 inch)").unwrap().group, "", "dragged out");
    let tree = h.get_all_by_label("End Mill (0.5 inch)").map(|n| n.rect().center()).min_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
    click_at(&mut h, tree);
    h.run();
    click(&mut h, "Use This Tool");
    assert!(h.state().doc.tools.iter().any(|t| t.group == "Roughing"), "kept with the tools");
    assert_eq!(h.state().doc.tool_groups, ["Roughing"], "and the group with the project");
    let text = serde_json::to_string(&h.state().doc.tools).unwrap();
    assert_eq!(text.matches("\"group\"").count(), 1, "only grouped tools say so");
}

#[test]
fn the_tool_list_chooses_a_tool_for_the_form() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().right_open = true;
    h.run();
    click(&mut h, "Profile toolpath");
    click(&mut h, "Change...");
    assert!(h.state().tool_list.open);
    click(&mut h, "End Mill (0.5 inch)");
    click(&mut h, "Use This Tool");
    assert!(!h.state().tool_list.open);
    match &h.state().right {
        RightMode::Op { op, .. } => assert_eq!(op.tool.label(), "End Mill (0.5 inch)"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_loaded_post_processor_shows_in_the_save_form_with_its_limits() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let def = crate::cam::postp::PostDef::parse(
        "POST_NAME = \"Shop Router\"\nFILE_EXTENSION = \"tap\"\nSUBSTITUTE = \"x\"\nbegin RAPID_MOVE\n\"G0\"\nbegin FEED_MOVE\n\"G1\"\n",
        &|_| None,
    )
    .unwrap();
    h.state_mut().posts.loaded.push(def);
    h.state_mut().posts.index = crate::cam::toolpath::POSTS.len();
    h.state_mut().right_open = true;
    h.state_mut().right = RightMode::Save;
    h.run();
    h.get_by_label("Add .pp files...");
    h.get_by_label("Add a folder...");
    h.get_by_label("Writes .tap files in the job's unit (inches).");
    h.get_by_label("Arcs are written as short straight lines.");
    assert!(h.query_by_label("SUBSTITUTE is not applied.").is_none());
    click(&mut h, "Remove this post processor");
    assert!(h.state().posts.loaded.is_empty());
    assert_eq!(h.state().posts.index, 0);
}

#[test]
fn an_svg_file_comes_in_selected_and_at_its_real_size() {
    let dir = std::env::temp_dir().join(format!("burin-svg-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("plate.svg");
    std::fs::write(
        &file,
        r#"<svg width="2in" height="2in" viewBox="0 0 2 2"><rect x="0.5" y="0.5" width="1" height="1"/><text>hi</text></svg>"#,
    )
    .unwrap();
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let steps = h.state().undo.len();
    h.state_mut().import_drawing(&file).unwrap();
    h.run();
    assert_eq!(h.state().doc.vectors.len(), 1);
    assert_eq!(h.state().selected.len(), 1);
    assert_eq!(h.state().undo.len(), steps + 1);
    let (lo, hi) = crate::geom::bbox(&h.state().doc.vectors[0].paths).unwrap();
    assert!((hi[0] - lo[0] - 1.0).abs() < 1e-6 && (lo[1] - 0.5).abs() < 1e-6, "{lo:?} {hi:?}");
    assert!(h.state().status.contains("1 objects were left out"), "{}", h.state().status);
    let bad = dir.join("empty.svg");
    std::fs::write(&bad, r#"<svg width="2in" height="2in" viewBox="0 0 2 2"/>"#).unwrap();
    assert!(h.state_mut().import_drawing(&bad).unwrap_err().contains("no lines"));
    assert!(h.state_mut().import_drawing(&dir.join("gone.svg")).unwrap_err().contains("Could not read"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_save_form_offers_arcs_and_the_file_uses_them() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let id = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle([5.0, 5.0], 2.0))], Prim::Free);
    h.state_mut().selected = vec![id];
    h.state_mut().start_op(crate::cam::toolpath::OpKind::Profile);
    h.state_mut().calculate_op();
    h.state_mut().right = RightMode::Save;
    h.state_mut().right_open = true;
    h.run();
    assert!(!h.state().output.arcs, "off until asked for");
    let plain = h.state().gcode_text(None).unwrap();
    assert!(!plain.contains("G3") && !plain.contains("G2 "));
    click(&mut h, "Write curves as arcs (G2 / G3)");
    assert!(h.state().output.arcs);
    let text = h.state().gcode_text(None).unwrap();
    assert!(text.lines().any(|l| l.starts_with("G2 ") || l.starts_with("G3 ")), "{text}");
    assert!(text.len() < plain.len() / 2, "{} vs {}", text.len(), plain.len());
}

#[test]
fn the_planetcnc_format_is_in_the_list_and_uses_arcs() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().doc.set_units(crate::ui::app::Units::Mm);
    let circle = Prim::Circle { c: [100.0, 100.0], r: 40.0 };
    let id = h.state_mut().doc.add_vector(circle.paths(), circle);
    h.state_mut().selected = vec![id];
    h.state_mut().start_op(crate::cam::toolpath::OpKind::Profile);
    h.state_mut().calculate_op();
    h.state_mut().right = RightMode::Save;
    h.state_mut().right_open = true;
    let planet = crate::cam::toolpath::POSTS.iter().position(|p| p.0 == crate::cam::planetcnc::NAME).unwrap();
    h.state_mut().posts.index = planet;
    h.state_mut().output.arcs = true;
    h.run();
    h.get_by_label("Laid out like your own PlanetCNC file, in millimetres.");
    let text = h.state().gcode_text_named(None, "sample").unwrap();
    assert!(text.starts_with("(sample)\r\n(Created: "), "{}", &text[..40]);
    assert!(text.contains("G21 G17 G40 G49 G90 G91.1 G94"));
    assert!(text.lines().any(|l| l.starts_with("G02 ") || l.starts_with("G03 ")));
    assert!(text.ends_with("G53 G00 Z#<_tc_safeheight>\r\nM2\r\n"));
    assert_eq!(h.state().post_extension(planet), "gcode");
}

#[test]
fn a_folder_of_post_processors_is_read_with_its_subfolders() {
    let dir = std::env::temp_dir().join(format!("burin-post-folders-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("01-Misc/deep")).unwrap();
    for f in ["a.pp", "notes.txt", "01-Misc/b.pp", "01-Misc/deep/c.PP"] {
        std::fs::write(dir.join(f), "x").unwrap();
    }
    let names: Vec<String> = App::post_files_in(&dir).iter().map(|p| p.file_name().unwrap().to_string_lossy().to_string()).collect();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(names, ["a.pp", "b.pp", "c.PP"]);
}

#[test]
fn a_drawing_file_in_an_older_character_set_still_comes_in() {
    let dir = std::env::temp_dir().join(format!("burin-latin-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("plan.dxf");
    let mut bytes = b"999\nd\xE9coupe\n0\nSECTION\n2\nENTITIES\n0\nLINE\n10\n0\n20\n0\n11\n2\n21\n0\n0\nENDSEC\n0\nEOF\n".to_vec();
    bytes.extend_from_slice(b"\n");
    std::fs::write(&file, bytes).unwrap();
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().import_drawing(&file).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(h.state().doc.vectors.len(), 1);
}

#[test]
fn a_boards_drill_and_outline_files_come_in_on_layers_of_their_own() {
    let dir = std::env::temp_dir().join(format!("burin-board-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let drill = dir.join("plate.drl");
    std::fs::write(&drill, "M48\nMETRIC\nT1C0.8\nT2C3.0\n%\nT1\nX10.0Y10.0\nX20.0Y10.0\nT2\nX40.0Y20.0\nM30\n").unwrap();
    let edge = dir.join("plate.gko");
    std::fs::write(
        &edge,
        "%FSLAX46Y46*%\n%MOMM*%\n%ADD10C,0.1*%\nD10*\nX0Y0D02*\nX50000000Y0D01*\nX50000000Y30000000D01*\nX0Y30000000D01*\nX0Y0D01*\nM02*\n",
    )
    .unwrap();
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().doc.job.units = crate::ui::app::Units::Mm;
    h.state_mut().import_drawing(&drill).unwrap();
    h.state_mut().import_drawing(&edge).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let a = h.state();
    let names: Vec<&str> = a.doc.layers.iter().map(|l| l.name.as_str()).collect();
    assert!(names.contains(&"plate Ø0.80 mm") && names.contains(&"plate Ø3.00 mm") && names.contains(&"plate"), "{names:?}");
    assert_eq!(a.doc.vectors.len(), 4);
    // The outline is one closed shape, lined up with the holes.
    let outline = a.doc.vectors.last().unwrap();
    assert!(outline.paths[0].closed);
    assert_eq!(crate::geom::bbox(&outline.paths), Some(([0.0, 0.0], [50.0, 30.0])));
}

#[test]
fn a_crv3d_project_opens_as_a_new_job() {
    use crate::model3d::crv3d::tests::{material, sample};
    let dir = std::env::temp_dir().join(format!("burin-crv3d-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("sample.crv3d");
    std::fs::write(&file, crate::model3d::crv3d::tests::sample_compound(&material([0.0, -200.0, -13.0], [300.0, 0.0, 0.0], 3), &sample()))
        .unwrap();
    let mut h = harness();
    h.state_mut().open_path(file.clone()).unwrap();
    h.run();
    std::fs::remove_dir_all(&dir).unwrap();
    let a = h.state();
    assert_eq!(a.screen, Screen::Work);
    let j = &a.doc.job;
    assert_eq!((j.width, j.height, j.thickness), (300.0, 200.0, 13.0));
    assert_eq!(j.units, crate::ui::app::Units::Mm);
    assert_eq!(j.datum, Datum::TopLeft);
    assert!(!j.use_offset, "the file's zero is the top left corner");
    assert!(!j.z_on_bed);
    assert_eq!(j.origin(), [0.0, 200.0]);
    assert_eq!(a.doc.vectors.len(), 3);
    assert_eq!(a.doc.layers.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["per\u{e7}age", "courbes"]);
    assert_eq!(a.doc.layers[0].color, [255, 0, 0]);
    assert_eq!(a.doc.vectors.iter().map(|v| v.layer).collect::<Vec<_>>(), [0, 0, 1]);
    // On the sheet, measured from its bottom left, and the same distance from the machine's zero.
    let (lo, hi) = crate::geom::bbox(&a.doc.vectors[0].paths).unwrap();
    assert_eq!((lo, hi), ([10.0, 140.0], [110.0, 190.0]));
    assert_eq!([lo[0] - j.origin()[0], hi[1] - j.origin()[1]], [10.0, -10.0], "as in the file");
    assert!(a.path.is_none(), "saving won't overwrite the file it came from");
    assert!(a.status.contains("3 shapes on 2 layers, 0 toolpaths"), "{}", a.status);
    // Circles are recognised, so the circle tool can edit them.
    assert!(crate::geom::as_circle(&a.doc.vectors[1].paths[0]).is_some());
}

#[test]
fn a_project_that_cant_be_read_leaves_the_current_job_alone() {
    let dir = std::env::temp_dir().join(format!("burin-crv3d-bad-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("broken.crv3d");
    std::fs::write(&file, b"not really a project").unwrap();
    let (mut h, _) = job_with_shape(Prim::Circle { c: [3.0, 3.0], r: 1.0 });
    let e = h.state_mut().open_path(file).unwrap_err();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(e.contains("not a project file"), "{e}");
    assert_eq!(h.state().doc.vectors.len(), 1);
}

#[test]
fn opening_a_project_brings_its_toolpaths_with_their_tool_settings_and_moves() {
    use crate::cam::toolpath::{OpKind, Side};
    let a = opened_with_toolpath("tp");
    assert_eq!(a.doc.toolpaths.len(), 1);
    assert!(a.status.contains("1 toolpaths"), "{}", a.status);
    assert!(a.right_open, "the list is shown");
    let t = &a.doc.toolpaths[0];
    assert_eq!(t.op.name, "Contour \u{e9}");
    assert_eq!(t.op.kind, OpKind::Profile);
    assert_eq!(t.op.side, Side::Outside);
    assert_eq!((t.op.start_depth, t.op.cut_depth, t.op.allowance, t.op.dwell), (0.0, 6.0, 0.25, 1.5));
    let tool = &t.op.tool;
    assert_eq!((tool.name.as_str(), tool.dia, tool.feed, tool.plunge, tool.rpm, tool.number), ("Fraise 3", 3.0, 800.0, 200.0, 18000.0, 3));
    assert!((tool.stepover - 0.4).abs() < 1e-9, "a share of the diameter here: {}", tool.stepover);
    assert_eq!((a.doc.machine.safe_z, a.doc.machine.plunge_gap), (15.0, 2.0));
    // Moves sit on the sheet like the shapes do: 200 up from the file's Y.
    assert_eq!(a.doc.machine_on_job().home, [0.0, 200.0, 20.0]);
    assert_eq!(a.doc.machine.home, [0.0, 0.0, 20.0], "measured from the zero, at the sheet's top left here");
    assert_eq!(t.moves[0], crate::cam::toolpath::Move { p: [0.0, 200.0, 20.0], rapid: true, join: false });
    assert_eq!(t.moves[1], crate::cam::toolpath::Move { p: [10.0, 190.0, 15.0], rapid: true, join: false });
    // It comes down fast to just above the material, then slowly.
    assert_eq!(t.moves[2], crate::cam::toolpath::Move { p: [10.0, 190.0, 2.0], rapid: true, join: false });
    assert_eq!(t.moves[3], crate::cam::toolpath::Move { p: [10.0, 190.0, -6.0], rapid: false, join: false });
    // It knows which shapes it was made from.
    assert_eq!(t.op.source.len(), 1);
    assert!(!t.op.paths.is_empty());
}

#[test]
fn the_machine_file_uses_the_projects_own_arcs_and_positions() {
    let mut a = opened_with_toolpath("tp-file");
    a.posts.index = crate::cam::toolpath::POSTS.iter().position(|p| p.0 == crate::cam::planetcnc::NAME).unwrap();
    a.output.arcs = true;
    let text = a.gcode_text_named(None, "sample").unwrap();
    let lines: Vec<&str> = text.lines().filter(|l| l.starts_with("G0")).collect();
    // Positions are back in the file's own coordinates, counted from its zero.
    assert!(lines.contains(&"G00 X10.000 Y-10.000 Z15.000"), "{lines:?}");
    assert!(lines.contains(&"G00 Z2.000"), "{lines:?}");
    assert!(lines.contains(&"G01 Z-6.000 F200.0"), "{lines:?}");
    assert!(lines.contains(&"G01 X110.000 F800.0"), "{lines:?}");
    // The two small sides of the curve are one arc, as the file records it.
    assert_eq!(lines.iter().filter(|l| l.starts_with("G03") || l.starts_with("G02")).count(), 1, "{lines:?}");
    assert!(text.contains("S18000.00 M3") && text.contains("T3 M6 (Fraise 3)"));
}

#[test]
fn its_moves_stay_exact_through_saving_until_the_toolpath_is_calculated_here() {
    let a = opened_with_toolpath("tp-save");
    let dir = std::env::temp_dir().join(format!("burin-tp-reopen-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("copie.burin");
    let mut a = a;
    a.save_to(file.clone()).unwrap();
    let mut b = App::default();
    b.open_path(file).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(b.doc.toolpaths[0].moves, a.doc.toolpaths[0].moves);
    assert!(b.doc.toolpaths[0].kept_steps.is_some());
    // Changing the shape it was made from works it out here instead.
    let id = b.doc.toolpaths[0].op.source[0];
    if let Some(v) = b.doc.vectors.iter_mut().find(|v| v.id == id) {
        for q in v.paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
            q[0] += 5.0;
        }
    }
    b.recalculate_all();
    assert!(b.doc.toolpaths[0].kept_moves.is_none() && b.doc.toolpaths[0].kept_steps.is_none());
}

#[test]
fn a_toolpath_from_a_project_file_follows_its_shape_and_keeps_its_settings() {
    let mut a = opened_with_toolpath("tp-follow");
    a.doc.toolpaths[0].op.climb = false;
    let saved = a.doc.toolpaths[0].moves.clone();
    // Nothing changed: its moves stay exactly as they came, even when asked to recalculate.
    a.recalculate_all();
    a.recalculate_all();
    assert!(std::sync::Arc::ptr_eq(&saved, &a.doc.toolpaths[0].moves) || saved == a.doc.toolpaths[0].moves);
    assert!(a.status.contains("kept as saved"), "{}", a.status);
    let id = a.doc.toolpaths[0].op.source[0];
    for q in a.doc.vectors.iter_mut().filter(|v| v.id == id).flat_map(|v| v.paths.iter_mut()).flat_map(|p| p.pts.iter_mut()) {
        q[0] += 5.0;
    }
    a.recalculate_all();
    let t = &a.doc.toolpaths[0];
    assert!(t.kept_moves.is_none(), "worked out again");
    assert_ne!(saved, t.moves);
    assert!(!t.op.climb, "with the file's own settings");
}

#[test]
fn a_new_job_starts_in_millimetres_with_mm_tools() {
    let mut h = harness();
    h.state_mut().metric_by_default = true;
    h.run();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let j = &h.state().doc.job;
    assert_eq!((j.units, j.width, j.height, j.thickness), (Units::Mm, 600.0, 400.0, 18.0));
    assert!((h.state().doc.machine.safe_z - 5.08).abs() < 1e-9);
    h.state_mut().selected.clear();
    h.get_all_by_label("Toolpaths").last().unwrap().click();
    h.run();
    click(&mut h, "Profile toolpath");
    let RightMode::Op { op, .. } = &h.state().right else { panic!() };
    assert!(op.tool.metric, "{}", op.tool.label());
    assert_eq!(op.cut_depth, 18.0);
    // Still a choice: inches are one click away and convert.
}

#[test]
fn the_sample_opens_in_millimetres_too() {
    let mut a = App { metric_by_default: true, ..App::default() };
    a.load_sample();
    assert_eq!(a.doc.job.units, Units::Mm);
    assert!((a.doc.job.width - 254.0).abs() < 1e-6);
    assert!(a.doc.toolpaths.iter().all(|t| t.op.tool.metric));
}

#[test]
fn a_file_of_several_toolpaths_goes_home_once_and_home_follows_the_zero() {
    let mut h = job_with_square([5.0, 5.0]);
    h.get_all_by_label("Toolpaths").last().unwrap().click();
    h.run();
    let square = h.state().doc.vectors[0].id;
    for _ in 0..2 {
        h.state_mut().selected = vec![square];
        h.state_mut().start_op(crate::cam::toolpath::OpKind::Profile);
        h.run();
        click(&mut h, "Calculate");
        h.run();
    }
    assert_eq!(h.state().doc.toolpaths.len(), 2);
    let moved = |code: &str| -> Vec<(f64, f64)> {
        let word =
            |line: &str, letter: char| line.split_whitespace().find_map(|w| w.strip_prefix(letter).and_then(|v| v.parse::<f64>().ok()));
        let (mut x, mut y) = (None, None);
        let mut out = Vec::new();
        for line in code.lines().filter(|l| l.starts_with("G0") || l.starts_with("G1") || l.starts_with('X') || l.starts_with('Y')) {
            x = word(line, 'X').or(x);
            y = word(line, 'Y').or(y);
            if let (Some(a), Some(b)) = (x, y) {
                out.push((a, b));
            }
        }
        out
    };
    let times_at_home = |points: &[(f64, f64)], home: (f64, f64)| {
        let mut stops = 0;
        let mut was_there = false;
        for p in points {
            let here = (p.0 - home.0).abs() < 1e-3 && (p.1 - home.1).abs() < 1e-3;
            stops += usize::from(here && !was_there);
            was_there = here;
        }
        stops
    };
    let code = h.state().gcode_text(None).unwrap();
    let points = moved(&code);
    assert_eq!(points[0], (0.0, 0.0), "starts at home: {code}");
    assert_eq!(times_at_home(&points, (0.0, 0.0)), 2, "there at the start and end only");
    // With the zero moved, home is still X0 Y0 for the machine, and so is a new place on the job.
    h.state_mut().doc.job.set_origin([3.0, 2.0]);
    let code = h.state().gcode_text(None).unwrap();
    let points = moved(&code);
    assert_eq!(points[0], (0.0, 0.0), "{code}");
    assert_eq!(*points.last().unwrap(), (0.0, 0.0), "{code}");
    assert_eq!(times_at_home(&points, (0.0, 0.0)), 2, "{code}");
    let on_job = h.state().doc.machine_on_job().home;
    assert_eq!((on_job[0], on_job[1]), (3.0, 2.0));
}

#[test]
fn leaving_unsaved_work_asks_first() {
    use crate::ui::app::Leave;
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    // A new job with nothing in it has nothing to lose.
    h.state_mut().leave_for(Leave::New);
    assert_eq!(h.state().leave, None);

    let id = h
        .state_mut()
        .doc
        .add_vector(vec![crate::geom::Path::closed(crate::geom::circle([3.0, 3.0], 1.0))], Prim::Circle { c: [3.0, 3.0], r: 1.0 });
    h.state_mut().checkpoint();
    assert!(h.state().has_unsaved_work());
    h.state_mut().leave_for(Leave::New);
    h.run();
    assert_eq!(h.state().leave, Some(Leave::New));
    // A form behind it may have its own: the window on top is the last one.
    h.get_all_by_label("Cancel").last().unwrap().click();
    h.run();
    assert_eq!(h.state().leave, None);
    assert!(h.state().doc.vectors.iter().any(|v| v.id == id), "cancel keeps it");

    h.state_mut().leave_for(Leave::New);
    h.run();
    click(&mut h, "Don't Save");
    h.run();
    assert!(h.state().doc.vectors.is_empty(), "the person chose to drop it");
    assert!(!h.state().has_unsaved_work());
}

#[test]
fn a_project_saved_over_itself_is_whole_and_leaves_nothing_beside_it() {
    let dir = std::env::temp_dir().join(format!("burin-save-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("one.burin");
    let mut a = App::default();
    a.load_sample();
    a.save_to(file.clone()).unwrap();
    a.save_to(file.clone()).unwrap();
    let names: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name()).collect();
    assert_eq!(names.len(), 1, "{names:?}");
    let mut b = App::default();
    b.open_path(file).unwrap();
    assert_eq!(b.doc.vectors.len(), a.doc.vectors.len());
    // Somewhere it can't be written is said, and the work still counts as unsaved.
    a.dirty = true;
    assert!(a.save_to(dir.join("missing").join("two.burin")).is_err());
    assert!(a.dirty);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_machine_file_is_refused_when_it_would_cut_the_wrong_thing() {
    use crate::cam::postp::PostDef;
    use crate::cam::toolpath::{blank_op, default_tools, generate, JobSize, OpKind};
    let mut a = App::default();
    let tools = default_tools();
    let id =
        a.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle([3.0, 3.0], 1.0))], Prim::Circle { c: [3.0, 3.0], r: 1.0 });
    let paths = a.doc.vectors[0].paths.clone();
    let (machine, job) = (a.doc.machine_on_job(), JobSize { width: 10.0, height: 10.0, thickness: 1.0 });
    let add = |a: &mut App, tool: crate::cam::toolpath::Tool, name: &str| {
        let mut op = blank_op(OpKind::Profile, name.to_string(), tool, 0.1, paths.clone());
        op.source = vec![id];
        let moves = generate(&op, machine, &job, None).unwrap();
        a.keep_for_test(op, moves);
    };
    add(&mut a, tools[0].clone(), "First");
    assert_eq!(a.output_problem(None), None);

    // The shape moved and the toolpath didn't manage to follow.
    let keep = a.doc.vectors[0].paths.clone();
    a.doc.vectors[0].paths = vec![crate::geom::Path::closed(crate::geom::circle([6.0, 6.0], 1.0))];
    assert!(a.output_problem(None).is_some_and(|m| m.contains("First")));
    // Only the toolpath being saved counts.
    a.doc.toolpaths[0].visible = false;
    assert_eq!(a.output_problem(None), None);
    a.doc.toolpaths[0].visible = true;
    a.doc.vectors.clear();
    assert!(a.output_problem(None).is_some_and(|m| m.contains("First")), "its shape has gone");
    a.doc.add_vector(keep, Prim::Free);
    let new_id = a.doc.vectors[0].id;
    a.doc.toolpaths[0].op.source = vec![new_id];
    assert_eq!(a.output_problem(None), None);

    // Two different tools, through a post that has no way to ask for the second.
    let other = tools.iter().find(|t| t.dia != tools[0].dia).unwrap().clone();
    add(&mut a, other, "Second");
    a.doc.toolpaths[1].op.source = vec![new_id];
    let base = "POST_NAME = \"Plain (*.nc)\"\nFILE_EXTENSION = \"nc\"\nUNITS = \"INCHES\"\nVAR X_POSITION = [X|A|X|1.3]\nVAR Y_POSITION = [Y|A|Y|1.3]\nVAR Z_POSITION = [Z|A|Z|1.3]\nbegin RAPID_MOVE\n\"G0[X][Y][Z]\"\nbegin FEED_MOVE\n\"G1[X][Y][Z]\"\n";
    a.posts.loaded.push(PostDef::parse(base, &|_| None).unwrap());
    a.posts.index = crate::cam::toolpath::POSTS.len();
    assert!(a.output_problem(None).is_some_and(|m| m.contains("can't change tool")));
    assert_eq!(a.output_problem(Some(0)), None, "one at a time is fine");
    a.posts.loaded[0] = PostDef::parse(&format!("{base}begin TOOLCHANGE\n\"M6\"\n"), &|_| None).unwrap();
    assert_eq!(a.output_problem(None), None);
    // The built-in formats all stop for the tool, so they're never refused for it.
    a.posts.index = 0;
    assert_eq!(a.output_problem(None), None);
}

#[test]
fn moving_a_piece_leaves_its_toolpaths_until_recalculate_and_the_file_says_why() {
    let (mut h, outline, hole, _) = sheet_with_a_piece();
    h.state_mut().selected = vec![hole];
    h.state_mut().start_op(crate::cam::toolpath::OpKind::Drill);
    h.state_mut().calculate_op();
    h.state_mut().right = RightMode::List;
    h.state_mut().view3d = false;
    h.run();
    let moves = h.state().doc.toolpaths[0].moves.clone();
    assert_eq!(h.state().doc.toolpaths[0].op.source, [hole], "made from the hole alone");
    h.state_mut().selected = vec![outline];
    h.run();
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert!(std::sync::Arc::ptr_eq(&moves, &h.state().doc.toolpaths[0].moves), "not recalculated");
    assert_eq!(h.state().stale.behind, [0], "the hole went with the piece");
    assert!(h.state_mut().output_problem(None).is_some_and(|m| m.contains("Recalculate")));
    click(&mut h, "Recalculate all toolpaths");
    assert!(h.state().stale.behind.is_empty());
    assert_eq!(h.state_mut().output_problem(None), None);
}

#[test]
fn a_piece_is_saved_with_the_project() {
    let (h, outline, hole, _) = sheet_with_a_piece();
    let text = serde_json::to_string(&h.state().doc).unwrap();
    let back: crate::ui::app::Doc = serde_json::from_str(&text).unwrap();
    let piece = |id: u64| back.vectors.iter().find(|v| v.id == id).unwrap().piece;
    assert!(piece(outline).is_some());
    assert_eq!(piece(outline), piece(hole));
}

#[test]
fn one_piece_is_cut_alone_and_the_project_stays_as_it_was() {
    let (mut h, outline, hole, _) = cut_piece();
    h.state_mut().selected = vec![outline, hole];
    h.state_mut().copy_selected();
    h.state_mut().paste();
    h.state_mut().translate_selected(4.0, 0.0);
    h.state_mut().recalculate_all();
    h.run();
    let rows = h.state().doc.pieces();
    let (first, second) = (rows[0].id, rows[1].id);
    let across = |moves: &[crate::cam::toolpath::Move]| {
        let cut: Vec<f64> = moves.iter().filter(|m| m.p[2] < -1e-9).map(|m| m.p[0]).collect();
        (cut.iter().copied().fold(f64::MAX, f64::min), cut.iter().copied().fold(f64::MIN, f64::max))
    };
    let whole = across(&h.state().doc.toolpaths[1].moves);
    assert!(whole.1 - whole.0 > 4.0, "the shared toolpath cuts both");
    let kept = h.state().doc.toolpaths[1].moves.clone();
    let made = h.state_mut().piece_toolpaths(first, None).unwrap();
    assert_eq!(made.len(), 2);
    let (lo, hi) = across(&made[1].moves);
    assert!(hi - lo < 3.0 && hi < 6.0, "the first alone: {lo} to {hi}");
    let (lo2, _) = across(&h.state_mut().piece_toolpaths(second, None).unwrap()[1].moves);
    assert!(lo2 > lo + 3.0, "the second alone");
    assert!(std::sync::Arc::ptr_eq(&kept, &h.state().doc.toolpaths[1].moves), "the project's toolpath is untouched");
    let text = h.state_mut().piece_gcode(first, None, "piece").unwrap();
    assert!(text.len() < h.state().gcode_text(None).unwrap().len());
    // Only ticked toolpaths, and none that cut it means no file.
    for t in &mut h.state_mut().doc.toolpaths {
        t.visible = false;
    }
    assert!(h.state_mut().piece_gcode(first, None, "piece").is_err());
    assert_eq!(h.state_mut().piece_toolpaths(first, Some(0)).unwrap().len(), 1);
}

#[test]
fn the_save_form_can_choose_one_piece() {
    let (mut h, _, _, _) = cut_piece();
    let first = h.state().doc.pieces()[0].id;
    h.state_mut().right = RightMode::Save;
    h.run();
    h.state_mut().save_piece = Some(first);
    h.run();
    // A piece that's gone isn't kept as the choice.
    h.state_mut().selected = h.state().doc.pieces()[0].shapes.clone();
    h.state_mut().release_piece();
    h.run();
    assert_eq!(h.state().save_piece, None);
}

#[test]
fn merging_real_toolpaths_keeps_every_cut_and_makes_a_machine_file() {
    use crate::cam::toolpath::{self, JobSize, OpKind};
    use crate::geom::{rect, Path};
    let mut h = job_with_square([1.0, 1.0]);
    let tool = toolpath::default_tools().remove(0);
    let squares = |size: f64| vec![Path::closed(rect([2.5, 2.5], size, size, 0.0)), Path::closed(rect([7.5, 2.5], size, size, 0.0))];
    let (machine, job) = {
        let d = &h.state().doc;
        (d.machine_on_job(), JobSize { width: d.job.width, height: d.job.height, thickness: d.job.thickness })
    };
    for (kind, name, depth, paths) in [(OpKind::Pocket, "Inside", 0.1, squares(1.0)), (OpKind::Profile, "Around", 0.4, squares(3.0))] {
        let op = toolpath::blank_op(kind, name.into(), tool.clone(), depth, paths);
        let moves = toolpath::generate(&op, machine, &job, None).unwrap();
        assert!(!moves.is_empty());
        h.state_mut().doc.toolpaths.push(crate::ui::app::Toolpath {
            group: None,
            op,
            visible: true,
            color: [0, 0, 0],
            moves: std::sync::Arc::new(moves),
            kept_moves: None,
            kept_steps: None,
            face: 0,
            sheet: 0,
        });
    }
    h.state_mut().open_merge_form();
    h.run();
    click(&mut h, "Merge");
    let list = &h.state().doc.toolpaths;
    let moves = list[2].moves.clone();
    let cutting = |m: &[toolpath::Move]| m.iter().filter(|m| !m.rapid).count();
    assert_eq!(cutting(&moves), cutting(&list[0].moves) + cutting(&list[1].moves));

    // Everything on the left is cut before anything on the right, and each part goes shallow, then deep.
    let cuts: Vec<(f64, f64)> =
        toolpath::cuts_of(&moves, 0).iter().map(|c| (c.moves[1].p[0], c.moves.iter().map(|m| m.p[2]).fold(f64::MAX, f64::min))).collect();
    let part = |x: f64| x > 5.0;
    assert!(cuts.windows(2).all(|w| part(w[0].0) <= part(w[1].0)), "{cuts:?}");
    for side in [false, true] {
        let deepest: Vec<f64> = cuts.iter().filter(|c| part(c.0) == side).map(|c| c.1).collect();
        assert!(deepest.first().unwrap() > deepest.last().unwrap(), "the pocket before the outline: {deepest:?}");
    }
    let chosen = [&h.state().doc.toolpaths[2]];
    let file = h.state().gcode_from(&chosen, "merged.nc");
    assert!(file.is_some_and(|f| f.lines().count() as f64 > cutting(&moves) as f64 / 2.0));
}

#[test]
fn a_template_keeps_the_settings_and_finds_the_shapes_on_its_layer() {
    let mut h = job_with_square([3.0, 3.0]);
    a_layer_and_a_toolpath(&mut h);
    let file = h.state().template_of(true).unwrap();
    assert_eq!(file.toolpaths[0].layer.as_deref(), Some("Outlines"));
    assert!(file.toolpaths[0].op.paths.is_empty() && file.toolpaths[0].op.source.is_empty(), "no shapes go in the file");
    let text = serde_json::to_string(&file).unwrap();

    // Into a job with the layer: chosen by layer, and not calculated until asked.
    let mut other = job_with_square([6.0, 6.0]);
    other.state_mut().doc.layers.push(crate::ui::app::Layer::named("Outlines"));
    let at = other.state().doc.layers.len() - 1;
    other.state_mut().doc.vectors[0].layer = at;
    let shape = other.state().doc.vectors[0].id;
    other.state_mut().load_template(&text).unwrap();
    other.run();
    let tp = &other.state().doc.toolpaths[0];
    assert_eq!(tp.op.name, "Around");
    assert_eq!(tp.op.source, [shape]);
    assert!(tp.moves.is_empty());
    assert!(tp.op.selector.as_ref().unwrap().layers == [at]);
    assert_eq!(other.state().selected_tp, Some(0));
    assert!(other.state().tp_tools.template_waiting.is_none());
}

#[test]
fn a_template_asks_about_layers_this_job_does_not_have() {
    let mut h = job_with_square([3.0, 3.0]);
    a_layer_and_a_toolpath(&mut h);
    let text = serde_json::to_string(&h.state().template_of(false).unwrap()).unwrap();
    let start = || {
        let mut other = job_with_square([6.0, 6.0]);
        other.state_mut().load_template(&text).unwrap();
        other.run();
        other
    };
    // Asked first, with nothing added.
    let mut other = start();
    assert!(other.state().doc.toolpaths.is_empty());
    other.get_by_label("Outlines");
    click(&mut other, "Create these layers");
    assert!(other.state().doc.layers.iter().any(|l| l.name == "Outlines"));
    assert_eq!(other.state().doc.toolpaths.len(), 1);
    assert!(other.state().doc.toolpaths[0].op.source.is_empty(), "nothing is on the new layer yet");

    // Shapes moved onto the layer are picked up when recalculating.
    let at = other.state().doc.layers.iter().position(|l| l.name == "Outlines").unwrap();
    other.state_mut().doc.vectors[0].layer = at;
    other.state_mut().recalculate_all();
    for _ in 0..50 {
        other.run();
        if !other.state().doc.toolpaths[0].moves.is_empty() {
            break;
        }
    }
    assert!(!other.state().doc.toolpaths[0].moves.is_empty(), "{}", other.state().status);

    // Taking away what lacks a layer can leave nothing, and says so.
    let mut other = start();
    click(&mut other, "Remove their toolpaths");
    assert!(other.state().doc.toolpaths.is_empty());
    assert!(other.state().message.as_ref().unwrap().contains("No toolpaths were left"));

    // As they are: no shapes yet, to be chosen by editing.
    let mut other = start();
    let layers = other.state().doc.layers.len();
    click(&mut other, "Load them as they are");
    assert_eq!(other.state().doc.toolpaths.len(), 1);
    assert_eq!(other.state().doc.layers.len(), layers);
    other.state_mut().recalculate_all();
    other.run();
    assert!(other.state().doc.toolpaths[0].moves.is_empty());
    assert!(other.state().status.contains("can't follow the drawing"), "{}", other.state().status);
}

#[test]
fn a_template_changes_unit_with_the_job_and_refuses_what_it_cannot_keep() {
    let mut h = job_with_square([3.0, 3.0]);
    a_layer_and_a_toolpath(&mut h);
    let depth = h.state().doc.toolpaths[0].op.cut_depth;
    let dia = h.state().doc.toolpaths[0].op.tool.dia;
    let mut file = h.state().template_of(true).unwrap();
    file.metric = !file.metric;
    let text = serde_json::to_string(&file).unwrap();
    h.state_mut().load_template(&text).unwrap();
    h.run();
    let k = if h.state().doc.job.units == crate::ui::app::Units::Mm { 25.4 } else { 1.0 / 25.4 };
    let new = &h.state().doc.toolpaths[1].op;
    assert!(
        (new.cut_depth - depth * k).abs() < 1e-9 && (new.tool.dia - dia).abs() < 1e-9 + dia * 26.0,
        "{} {}",
        new.cut_depth,
        new.tool.dia
    );

    let mut newer = h.state().template_of(false).unwrap();
    newer.version = 2;
    let refused = h.state_mut().load_template(&serde_json::to_string(&newer).unwrap());
    assert!(refused.unwrap_err().contains("newer"));
    assert!(h.state_mut().load_template("not a template").is_err());

    h.state_mut().doc.toolpaths[0].op.merged = true;
    h.state_mut().selected_tp = Some(0);
    assert!(h.state().template_of(true).unwrap_err().contains("merged"));
    assert_eq!(h.state().template_of(false).unwrap().toolpaths.len(), 1, "others go, the merged one is left out");
}

#[test]
fn the_job_sheet_lists_the_setup_and_each_toolpath() {
    let mut h = job_with_square([3.0, 3.0]);
    a_layer_and_a_toolpath(&mut h);
    h.state_mut().doc.toolpaths[0].op.name = "Around <the> \"edge\" & more".into();
    let page = h.state().job_sheet_html("Wheel & hub");
    for part in [
        "<title>Wheel &amp; hub</title>",
        "Job layout",
        "<polygon",
        "Material setup",
        "Toolpath summary",
        "Around &lt;the&gt; &quot;edge&quot; &amp; more",
        "Feed rate",
        "Tool number",
        "Clearance height",
        "Total time",
    ] {
        assert!(page.contains(part), "{part}");
    }
    assert!(!page.contains("<the>"), "names can't break the page");
    assert!(!page.contains("Not calculated"));
    h.state_mut().doc.toolpaths[0].moves = Default::default();
    assert!(h.state().job_sheet_html("x").contains("Not calculated"));
}

#[test]
fn support_details_say_what_helps_and_nothing_private() {
    let mut h = job_with_square([3.0, 3.0]);
    a_layer_and_a_toolpath(&mut h);
    h.state_mut().path = Some("/somewhere/private/wheel.burin".into());
    let text = h.state().support_text();
    for part in ["Burin ", "System:", "3D quality", "Whole preview", "1 toolpaths"] {
        assert!(text.contains(part), "{part}: {text}");
    }
    assert!(!text.contains("private") && !text.contains("wheel"), "{text}");
    h.state_mut().support_open = true;
    h.run();
    click(&mut h, "Copy These Details");
    assert!(h.state().status.contains("Copied"));
}

#[test]
fn after_a_crash_it_says_so_and_a_report_can_be_read_and_sent_on() {
    let dir = scratch_folder("after");
    a_saved_crash(&dir);
    let mut h = harness();
    h.state_mut().data_dir = Some(dir.clone());
    h.state_mut().crashes.checked = false;
    h.state_mut().report.issues_page = Some("https://example.org/issues/new".into());
    // The draft on the project's page, as in a copy built without a mail address.
    h.state_mut().report.address = None;
    h.run();
    h.get_by_label("Burin didn't close normally last time. A report is on this computer, and nothing has been sent.");
    click(&mut h, "See the Report...");
    assert!(h.state().crashes.open);
    assert_eq!(h.state().crashes.unseen, 0);
    h.run();
    assert!(crate::ui::crash::list_in(&dir.join("crashes"))[0].seen, "told once");

    click(&mut h, "Report This...");
    assert!(!h.state().crashes.open);
    {
        let form = h.state().report.form.as_ref().unwrap();
        assert_eq!(form.title_of_draft(), "[Crash] index out of bounds");
    }
    click(&mut h, "Open a Draft in the Browser");
    let address = h.state().report.last_draft.clone().unwrap();
    assert!(address.starts_with("https://example.org/issues/new?title=%5BCrash%5D%20index"), "{address}");
    assert!(address.contains("src%2Fa.rs"), "the report is in it: {address}");
    assert!(h.state().report.form.is_some(), "the form stays open");

    // A second start has nothing new to say.
    let mut again = harness();
    again.state_mut().data_dir = Some(dir.clone());
    again.state_mut().crashes.checked = false;
    again.run();
    assert!(again.query_by_label("See the Report...").is_none());

    // And it can be deleted.
    let mut h = harness();
    h.state_mut().data_dir = Some(dir.clone());
    h.state_mut().crashes.checked = false;
    h.state_mut().crashes.open = true;
    h.run();
    click(&mut h, "Delete");
    assert!(crate::ui::crash::list_in(&dir.join("crashes")).is_empty());
    h.get_by_label("No crash reports.");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn feedback_needs_a_title_and_shows_exactly_what_would_go() {
    let mut h = job_with_square([3.0, 3.0]);
    h.state_mut().report.issues_page = Some("https://example.org/issues/new".into());
    // The draft on the project's page, as in a copy built without a mail address.
    h.state_mut().report.address = None;
    h.state_mut().path = Some("/somewhere/private/wheel.burin".into());
    let ctx = h.ctx.clone();
    h.state_mut().open_feedback(&ctx, None);
    h.run();
    assert!(h.state().report.want_picture.is_some(), "a picture from before the form is asked for");
    click(&mut h, "Open a Draft in the Browser");
    assert!(h.state().report.last_draft.is_none(), "not with no title");

    {
        let form = h.state_mut().report.form.as_mut().unwrap();
        form.title = "Holes".into();
        form.text = "A hole is missing".into();
    }
    h.run();
    click(&mut h, "An idea");
    click(&mut h, "Open a Draft in the Browser");
    let address = h.state().report.last_draft.clone().unwrap();
    assert!(address.contains("title=%5BIdea%5D%20Holes"), "{address}");
    assert!(address.contains("A%20hole%20is%20missing") && address.contains("Details"), "{address}");
    assert!(!address.contains("private") && !address.contains("wheel"), "{address}");
    click(&mut h, "Add the technical details below");
    click(&mut h, "Open a Draft in the Browser");
    assert!(!h.state().report.last_draft.clone().unwrap().contains("Details"));

    // With nowhere to send it, the text can still be copied.
    h.state_mut().report.issues_page = None;
    h.run();
    assert!(h.query_by_label("Open a Draft in the Browser").is_none());
    h.get_by_label("This copy of Burin doesn't know where to send drafts. Copy the text instead.");
    click(&mut h, "Copy the Text");
    h.get_by_label("Copied.");
}

#[test]
fn unsaved_work_is_copied_and_can_be_brought_back() {
    let dir = scratch_folder("recovery");
    let mut h = job_with_square([3.0, 3.0]);
    h.state_mut().data_dir = Some(dir.clone());
    h.state_mut().crashes.checked = true;
    h.state_mut().unsaved.every = Some(0);
    h.state_mut().path = Some("/nowhere/wheel.burin".into());
    h.state_mut().dirty = true;
    h.run();
    let found = crate::ui::files::recovery::find(&dir).expect("copied");
    assert_eq!(found.project.as_deref(), Some(std::path::Path::new("/nowhere/wheel.burin")));
    assert!(found.saved_at.starts_with("20"));

    // A new start offers it, and takes it back unsaved under the same name.
    let mut next = harness();
    next.state_mut().data_dir = Some(dir.clone());
    next.state_mut().crashes.checked = false;
    next.run();
    next.get_by_label("Get It Back");
    assert!(next.query_by_label("See the Report...").is_none());
    click(&mut next, "Get It Back");
    assert_eq!(next.state().doc.vectors.len(), 1);
    assert_eq!(next.state().path.as_deref(), Some(std::path::Path::new("/nowhere/wheel.burin")));
    assert!(next.state().dirty);

    // Saving makes the copy pointless.
    let saved = dir.join("wheel.burin");
    next.state_mut().save_to(saved).unwrap();
    next.run();
    assert!(crate::ui::files::recovery::find(&dir).is_none());

    // Put off, it stays for next time and isn't written over.
    crate::ui::files::recovery::write(&dir, &next.state().doc, None).unwrap();
    let before = std::fs::read(dir.join("recovery.burin")).unwrap();
    let mut later = harness();
    later.state_mut().data_dir = Some(dir.clone());
    later.state_mut().crashes.checked = false;
    later.run();
    later.get_by_label("Delete It");
    later.state_mut().unsaved.every = Some(0);
    later.state_mut().unsaved.left = true;
    later.state_mut().unsaved.found = None;
    later.state_mut().load_sample();
    later.state_mut().dirty = true;
    later.run();
    assert_eq!(std::fs::read(dir.join("recovery.burin")).unwrap(), before);

    // Refused, it's gone.
    let mut last = harness();
    last.state_mut().data_dir = Some(dir.clone());
    last.state_mut().crashes.checked = false;
    last.run();
    click(&mut last, "Delete It");
    assert!(crate::ui::files::recovery::find(&dir).is_none());
    let _ = std::fs::remove_dir_all(&dir);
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
    assert_eq!(other.state().doc.vectors.len(), 1);
    assert_eq!(other.state().path.as_ref(), Some(&saved));

    let mut wrong = harness();
    wrong.input_mut().dropped_files.push(std::sync::Arc::new(DroppedForTest(dir.join("picture.png"))));
    wrong.run();
    assert!(wrong.state().message.as_ref().unwrap().contains("picture.png"));

    // Work not saved is asked about first.
    let mut busy = job_with_square([3.0, 3.0]);
    busy.state_mut().dirty = true;
    busy.input_mut().dropped_files.push(std::sync::Arc::new(DroppedForTest(saved.clone())));
    busy.run();
    assert!(busy.state().leave.is_some());
    assert!(busy.state().path.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

/// The import button takes any file Burin reads, several at once, and says which it can't.
#[test]
fn any_files_are_imported_at_once() {
    let dir = scratch_folder("import-any");
    let mut h = job_with_square([3.0, 3.0]);
    let drawing = dir.join("a.svg");
    std::fs::write(&drawing, r#"<svg width="1in" height="1in" viewBox="0 0 96 96"><rect width="48" height="48"/></svg>"#).unwrap();
    let picture = dir.join("photo.webp");
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(20, 10, image::Rgba([200, 40, 10, 255])).write_to(&mut bytes, image::ImageFormat::WebP).unwrap();
    std::fs::write(&picture, bytes.into_inner()).unwrap();
    let odd = dir.join("notes.odt");
    std::fs::write(&odd, "x").unwrap();
    h.state_mut().import_files(&[drawing, picture.clone(), odd]);
    assert_eq!(h.state().doc.vectors.len(), 2);
    assert_eq!((h.state().doc.bitmaps.len(), h.state().doc.bitmaps[0].name.as_str()), (1, "photo.webp"));
    assert!(h.state().message.as_ref().is_some_and(|m| m.contains("notes.odt")));
    // Dropped on the window, the same.
    h.state_mut().message = None;
    h.input_mut().dropped_files.push(std::sync::Arc::new(DroppedForTest(picture)));
    h.run();
    assert_eq!(h.state().doc.bitmaps.len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The pictures inside an SVG come in with it, stay in the project, and can be carved.
#[test]
fn an_svgs_pictures_come_in_with_it() {
    let dir = scratch_folder("svg-pictures");
    let png = |c: u8| {
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(20, 10, image::Rgba([c, c, c, 255])).write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        bytes.into_inner()
    };
    std::fs::write(dir.join("beside.png"), png(200)).unwrap();
    let drawing = dir.join("badge.svg");
    let inside = crate::base64::encode(&png(0));
    let image = |x: u32, link: &str| format!(r#"<image x="{x}" y="0" width="96" height="96" href="{link}"/>"#);
    let all = [image(0, &format!("data:image/png;base64,{inside}")), image(200, "beside.png"), image(400, "../beside.png")].concat();
    std::fs::write(&drawing, format!(r#"<svg width="10in" height="10in" viewBox="0 0 960 960">{all}</svg>"#)).unwrap();
    let mut h = job_with_square([3.0, 3.0]);
    h.state_mut().import_files(&[drawing]);
    assert_eq!(h.state().message, None);
    let b = &h.state().doc.bitmaps;
    assert_eq!(b.len(), 2, "one inside, one beside; not the one elsewhere");
    // An inch wide, half as tall, in the middle of its place.
    assert!((b[0].width - 1.0).abs() < 1e-9 && (b[0].at[1] - 9.25).abs() < 1e-9, "{:?}", b[0].at);
    let text = h.state().doc.to_text().unwrap();
    let back = crate::ui::app::Doc::from_text(&text).unwrap_or_else(|_| panic!("the project opens again"));
    assert_eq!(back.bitmaps[0].data, b[0].data);
    // Its pixels come from the project itself.
    let mut other = App { doc: back, ..App::default() };
    assert_eq!(other.bitmap_image(0).map(|i| (i.w, i.h)), Some((20, 10)));
    // Carved turned on its side, it's taller than wide.
    (other.doc.bitmaps[0].width, other.doc.bitmaps[0].at, other.doc.bitmaps[0].angle) = (4.0, [3.0, 4.0], 90.0);
    other.start_op(crate::cam::toolpath::OpKind::Photo);
    other.calculate_op();
    let moves = &other.doc.toolpaths[0].moves;
    let (lo, hi) = moves.iter().filter(|m| m.p[2] < 0.0).fold(([f64::MAX; 2], [f64::MIN; 2]), |(lo, hi), m| {
        ([lo[0].min(m.p[0]), lo[1].min(m.p[1])], [hi[0].max(m.p[0]), hi[1].max(m.p[1])])
    });
    assert!(lo[0] > 3.9 && hi[0] < 6.1 && lo[1] < 3.2 && hi[1] > 6.8, "{lo:?} {hi:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn notes_stay_with_the_job_and_go_on_its_sheet() {
    let mut h = job_with_square([3.0, 3.0]);
    h.state_mut().doc.notes = "Screw down <well> first".into();
    let text = serde_json::to_string(&h.state().doc).unwrap();
    assert!(serde_json::from_str::<crate::ui::app::Doc>(&text).unwrap().notes.contains("well"));
    assert!(h.state().job_sheet_html("x").contains("Screw down &lt;well&gt; first"));
    h.state_mut().doc.notes.clear();
    assert!(!h.state().job_sheet_html("x").contains("<h2>Notes</h2>"));
    h.state_mut().notes_open = true;
    h.run();
    h.get_by_label("Saved with the job, printed on its job sheet, and written where a post processor asks for them. Start with a dot to see them each time the job opens.");
}

#[test]
fn notes_starting_with_a_dot_open_with_the_job() {
    let dir = scratch_folder("dot");
    let mut h = job_with_square([3.0, 3.0]);
    let file = dir.join("job.burin");
    h.state_mut().doc.notes = "Plain notes".into();
    h.state_mut().save_to(file.clone()).unwrap();
    let mut other = harness();
    other.state_mut().open_path(file.clone()).unwrap();
    assert!(!other.state().notes_open);
    h.state_mut().doc.notes = ".Read me first".into();
    h.state_mut().save_to(file.clone()).unwrap();
    other.state_mut().open_path(file).unwrap();
    assert!(other.state().notes_open);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn saving_keeps_the_earlier_version_and_it_can_be_opened_again() {
    let dir = scratch_folder("versions");
    let file = dir.join("wheel.burin");
    let mut h = job_with_square([3.0, 3.0]);
    h.state_mut().save_to(file.clone()).unwrap();
    assert!(crate::ui::files::backups::list(&file).is_empty(), "nothing before the first save");
    let id = h.state_mut().doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle([6.0, 6.0], 1.0))], Prim::Free);
    h.state_mut().save_to(file.clone()).unwrap();
    let versions = crate::ui::files::backups::list(&file);
    assert_eq!(versions.len(), 1);
    assert!(!std::fs::read_to_string(&versions[0].file).unwrap().contains(&format!("\"id\":{id},")), "the version before the circle");

    // From the window: the old one comes back unsaved, under the project's own name.
    h.state_mut().dirty = false;
    h.state_mut().backups_open = true;
    h.run();
    click(&mut h, "Open This Version");
    assert_eq!(h.state().doc.vectors.len(), 1);
    assert!(h.state().dirty);
    assert_eq!(h.state().path.as_ref(), Some(&file));
    assert!(!h.state().backups_open);

    // Saving it keeps the one with the circle, so nothing is lost either way.
    h.state_mut().save_to(file.clone()).unwrap();
    let versions = crate::ui::files::backups::list(&file);
    assert_eq!(versions.len(), 2);
    let texts: Vec<String> = versions.iter().map(|v| std::fs::read_to_string(&v.file).unwrap()).collect();
    assert!(texts.iter().any(|t| t.contains(&format!("\"id\":{id},"))));

    // Unsaved changes aren't thrown away by opening a version.
    h.state_mut().dirty = true;
    h.state_mut().backups_open = true;
    h.run();
    let shapes = h.state().doc.vectors.len();
    h.get_all_by_label("Open This Version").next().unwrap().click();
    h.run();
    assert_eq!(h.state().doc.vectors.len(), shapes);
    assert!(h.state().message.as_ref().unwrap().contains("first"));

    // Turned off, nothing more is kept.
    h.state_mut().message = None;
    h.state_mut().backup_settings.on = false;
    h.state_mut().doc.vectors.clear();
    h.state_mut().save_to(file.clone()).unwrap();
    assert_eq!(crate::ui::files::backups::list(&file).len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_backups_window_says_what_to_do_without_a_file() {
    let mut h = job_with_square([3.0, 3.0]);
    h.state_mut().backups_open = true;
    h.run();
    h.get_by_label("Save the project first: its backups are kept beside its file.");
    h.get_by_label("Keep the earlier version each time a project is saved");
}

#[test]
fn saving_stops_on_a_danger_until_told_to_go_on() {
    use crate::cam::toolpath::Move;
    let mut h = job_with_square([3.0, 3.0]);
    let mut op = crate::cam::toolpath::blank_op(
        crate::cam::toolpath::OpKind::Profile,
        "Around".into(),
        crate::cam::toolpath::default_tools().remove(0),
        0.25,
        Vec::new(),
    );
    op.tool.feed = 0.0;
    let moves = vec![
        Move { p: [0.0, 0.0, 0.8], rapid: true, join: false },
        Move { p: [1.0, 1.0, -0.1], rapid: false, join: false },
        Move { p: [2.0, 1.0, -0.1], rapid: false, join: false },
        Move { p: [0.0, 0.0, 0.8], rapid: true, join: false },
    ];
    h.state_mut().doc.toolpaths.push(crate::ui::app::Toolpath {
        group: None,
        op,
        visible: true,
        color: [0, 0, 0],
        moves: std::sync::Arc::new(moves),
        kept_moves: None,
        kept_steps: None,
        face: 0,
        sheet: 0,
    });
    h.state_mut().save_gcode_dialog();
    assert!(h.state().checks.open);
    assert_eq!(h.state().checks.for_save, Some(None));
    h.run();
    h.get_by_label("Danger");
    h.get_by_label("Save Anyway");
    // Opened from the menu, it's only a look: nothing to save.
    h.state_mut().checks.for_save = None;
    h.run();
    assert!(h.query_by_label("Save Anyway").is_none());
}

#[test]
fn another_programs_machine_file_comes_in_as_a_toolpath_that_stays_as_it_is() {
    let mut h = job_with_square([3.0, 3.0]);
    h.state_mut().doc.set_units(crate::ui::app::Units::Mm);
    h.state_mut().import_toolpath("other.nc", "G20\nG0 X1 Y1 Z0.2\nG1 Z-0.1\nG1 X2\nG0 Z0.2\n").unwrap();
    h.run();
    let tp = h.state().doc.toolpaths.last().unwrap().clone();
    assert_eq!(tp.op.name, "other.nc");
    assert!(tp.op.imported);
    let cut: Vec<[f64; 3]> = tp.moves.iter().filter(|m| !m.rapid).map(|m| m.p).collect();
    let zero = h.state().doc.job.origin();
    assert!((cut[1][0] - (50.8 + zero[0])).abs() < 1e-9, "inches turned to millimetres: {cut:?}");
    assert!(h.state().status.contains("Check its tool"));
    h.state_mut().selected_tp = Some(h.state().doc.toolpaths.len() - 1);
    h.state_mut().edit_toolpath();
    assert!(h.state().message.as_ref().unwrap().contains("another program"));
    h.state_mut().message = None;
    h.state_mut().recalculate_all();
    h.run();
    assert_eq!(*h.state().doc.toolpaths.last().unwrap().moves, *tp.moves, "recalculating leaves it alone");
    assert!(h.state_mut().import_toolpath("x.nc", "G0 X1\nM30").is_err());
}

#[test]
fn a_file_can_start_again_from_a_cut() {
    let mut h = harness();
    h.state_mut().load_sample();
    h.run();
    let profile = h.state().doc.toolpaths.iter().position(|t| crate::cam::toolpath::cuts_of(&t.moves, 0).len() >= 2).unwrap();
    let cuts = crate::cam::toolpath::cuts_of(&h.state().doc.toolpaths[profile].moves, 0);
    assert!(cuts.len() >= 2, "{}", cuts.len());
    let whole = h.state().gcode_text(None).unwrap();
    h.state_mut().resume.from = Some((profile, 1));
    let from = h.state().gcode_text(None).unwrap();
    h.state_mut().resume.from = None;
    assert!(from.lines().count() < whole.lines().count(), "a shorter file once started later");
    // It still comes from the clearance height down to where the second cut begins.
    let entry = cuts[1].moves[0].p;
    let moves = crate::cam::toolpath::moves_from_cut(
        &h.state().doc.toolpaths[profile].moves,
        1,
        h.state().doc.machine_on_job(),
        h.state().doc.toolpaths[profile].op.tool.metric,
    );
    let safe = h.state().doc.machine_on_job().safe_z;
    assert!(moves.iter().any(|m| m.rapid && m.p == [entry[0], entry[1], safe]));
    assert_eq!(moves.iter().filter(|m| !m.rapid).count(), cuts[1..].iter().map(|c| c.moves.len() - 1).sum::<usize>());
    h.state_mut().resume.open = true;
    h.run();
    h.get_by_label("Save From Here...");
}

#[test]
fn a_file_picked_in_the_web_version_opens_by_its_kind() {
    let dir = std::env::temp_dir().join(format!("burin-picked-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut h = job_with_square([3.0, 3.0]);
    let before = h.state().doc.toolpaths.len();
    let machine = dir.join("other.nc");
    std::fs::write(&machine, "G21\nG0 X1 Y1 Z2\nG1 Z-1\nG1 X5\nG0 Z2\n").unwrap();
    h.state_mut().open_picked(machine);
    h.run();
    assert_eq!(h.state().doc.toolpaths.len(), before + 1, "a machine file becomes a toolpath");
    assert!(h.state().doc.toolpaths.last().unwrap().op.imported);

    let shapes = h.state().doc.vectors.len();
    let drawing = dir.join("shape.svg");
    std::fs::write(&drawing, r#"<svg xmlns="http://www.w3.org/2000/svg" width="10mm" height="10mm" viewBox="0 0 10 10"><rect x="1" y="1" width="4" height="4"/></svg>"#).unwrap();
    h.state_mut().open_picked(drawing);
    h.run();
    assert!(h.state().doc.vectors.len() > shapes, "a drawing adds its shapes");

    h.state_mut().open_picked(dir.join("notes.odt"));
    assert!(h.state().message.as_ref().is_some_and(|m| m.contains("notes.odt")), "anything else is explained");
    let _ = std::fs::remove_dir_all(&dir);
    const { assert!(!crate::platform::WEB) };
    assert!(crate::platform::threads(true) >= 1);
}

#[test]
fn print_setup_lays_the_drawing_on_the_paper_chosen() {
    let mut h = job_with_square([1.0, 1.0]);
    h.get_all_by_role_and_label(egui::accesskit::Role::Button, "File").next().unwrap().click();
    h.run();
    h.get_by_label("Print Setup...").click();
    h.run();
    assert!(h.state().print_setup_open);
    assert!(h.query_by_label_contains("One page the size of the job").is_some());
    h.state_mut().print_setup.paper = crate::ui::files::printing::Paper::A4;
    h.run();
    // The job is 10 x 10 inches: 254 mm, over 190 x 277 mm of A4 inside the margins.
    assert!(h.query_by_label_contains("2 pages, 2 across and 1 up").is_some());
    h.get_by_label("Shrink to one page").click();
    h.run();
    assert!(h.state().print_setup.fit);
    assert!(h.query_by_label_contains("One page, at 74.8% of the real size.").is_some());
}

/// For looking into how far raster rows sit from the saved jobs': BURIN_JOBS=<folder> cargo test raster_rows_against -- --ignored --nocapture
#[test]
#[ignore = "probe: set BURIN_JOBS=<folder of jobs> and run with --ignored"]
fn raster_rows_against_saved_jobs() {
    let Ok(dir) = std::env::var("BURIN_JOBS") else { return };
    let mut files = Vec::new();
    let mut todo = vec![std::path::PathBuf::from(dir)];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                todo.push(p)
            } else if p.extension().is_some_and(|x| x == "crv3d") {
                files.push(p)
            }
        }
    }
    for file in files {
        let mut app = App::default();
        if app.open_project(&file).is_err() {
            continue;
        }
        for t in &app.doc.toolpaths {
            if t.op.kind != crate::cam::toolpath::OpKind::Pocket || !t.op.raster {
                continue;
            }
            let Some(saved) = &t.kept_moves else { continue };
            let step = if t.op.stepover > 0.0 { t.op.stepover } else { t.op.tool.dia * t.op.tool.stepover };
            let (s, k) = t.op.raster_angle.to_radians().sin_cos();
            let normal = [-s, k];
            let dir = [k, s];
            // Rows: cutting moves that run along the row direction.
            let mut ns: Vec<f64> = saved
                .windows(2)
                .filter(|w| {
                    !w[1].rapid && {
                        let d = [w[1].p[0] - w[0].p[0], w[1].p[1] - w[0].p[1]];
                        let len = d[0].hypot(d[1]);
                        len > step * 0.5 && ((d[0] * dir[0] + d[1] * dir[1]).abs() / len) > 0.9999
                    }
                })
                .map(|w| w[1].p[0] * normal[0] + w[1].p[1] * normal[1])
                .collect();
            ns.sort_by(f64::total_cmp);
            ns.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
            if ns.len() < 2 {
                continue;
            }
            let phase = |v: f64| v.rem_euclid(step);
            let (lo, hi) = crate::geom::bbox(&t.op.paths).unwrap();
            let radius = t.op.tool.dia / 2.0 + t.op.allowance;
            let extra = if t.op.profile_pass == crate::cam::toolpath::ProfilePass::None { 0.0 } else { t.op.raster_allowance.abs() };
            let first_for = |lo: [f64; 2], hi: [f64; 2]| {
                let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
                let reach = (hi[0] - c[0]).hypot(hi[1] - c[1]) * 1.05;
                c[0] * normal[0] + c[1] * normal[1] - reach
            };
            let inset = |d: f64| first_for([lo[0] + d, lo[1] + d], [hi[0] - d, hi[1] - d]);
            println!(
                "{} | {} | angle {} step {:.4} dia {:.4} allow {:.4} rallow {:.4} pass {:?} rows {}",
                file.file_name().unwrap().to_string_lossy(),
                t.op.name,
                t.op.raster_angle,
                step,
                t.op.tool.dia,
                t.op.allowance,
                t.op.raster_allowance,
                t.op.profile_pass,
                ns.len()
            );
            println!("   saved first {:.4} phase {:.4} | box lo {:?} hi {:?}", ns[0], phase(ns[0]), lo, hi);
            for (name, v) in
                [("raw", inset(0.0)), ("radius", inset(radius)), ("clear", inset(radius + extra)), ("dia", inset(t.op.tool.dia))]
            {
                println!("   {name:7} first {:.4} phase {:.4}", v, phase(v));
            }
            let shown: Vec<String> = ns.iter().take(12).map(|v| format!("{v:.4}({:.4})", phase(*v))).collect();
            println!("   rows {}", shown.join(" "));
            // The phase most rows share, in tenths of a millimetre.
            let mut counts = std::collections::BTreeMap::new();
            for v in &ns {
                *counts.entry((phase(*v) * 1000.0).round() as i64).or_insert(0) += 1;
            }
            let mut by: Vec<_> = counts.into_iter().collect();
            by.sort_by_key(|(_, n)| -(*n as i64));
            println!("   phases {:?}", &by[..by.len().min(4)]);
            let mine = crate::cam::toolpath::generate(
                &t.op,
                app.doc.machine_on_job(),
                &crate::cam::toolpath::JobSize { width: app.doc.job.width, height: app.doc.job.height, thickness: app.doc.job.thickness },
                None,
            )
            .unwrap_or_default();
            let mut ms: Vec<f64> = mine
                .windows(2)
                .filter(|w| {
                    !w[1].rapid && {
                        let d = [w[1].p[0] - w[0].p[0], w[1].p[1] - w[0].p[1]];
                        let len = d[0].hypot(d[1]);
                        len > step * 2.0 && ((d[0] * dir[0] + d[1] * dir[1]).abs() / len) > 0.9999
                    }
                })
                .map(|w| w[1].p[0] * normal[0] + w[1].p[1] * normal[1])
                .collect();
            ms.sort_by(f64::total_cmp);
            ms.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
            let shown: Vec<String> = ms.iter().take(12).map(|v| format!("{v:.4}({:.4})", phase(*v))).collect();
            println!("   burin {}", shown.join(" "));
            let hops = |m: &[crate::cam::toolpath::Move]| m.windows(2).filter(|w| w[1].rapid && !w[0].rapid).count();
            println!("   hops saved {} burin {}", hops(saved), hops(&mine));
            let at = |m: &[crate::cam::toolpath::Move]| {
                m.windows(2)
                    .filter(|w| w[1].rapid && !w[0].rapid)
                    .map(|w| format!("{:.2},{:.2}", w[0].p[0], w[0].p[1]))
                    .take(14)
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            println!("   saved at {}", at(saved));
            println!("   burin at {}", at(&mine));
        }
    }
}

/// Rapid travel of Shortest Path toolpaths against saved jobs: BURIN_JOBS=<folder> cargo test shortest_travel_against -- --ignored --nocapture
#[test]
#[ignore = "probe: set BURIN_JOBS=<folder of jobs> and run with --ignored"]
fn shortest_travel_against_saved_jobs() {
    let Ok(dir) = std::env::var("BURIN_JOBS") else { return };
    let mut files = Vec::new();
    let mut todo = vec![std::path::PathBuf::from(dir)];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                todo.push(p)
            } else if p.extension().is_some_and(|x| x == "crv3d") {
                files.push(p)
            }
        }
    }
    files.sort();
    let travel = |m: &[crate::cam::toolpath::Move]| {
        m.windows(2).filter(|w| w[1].rapid).map(|w| (w[1].p[0] - w[0].p[0]).hypot(w[1].p[1] - w[0].p[1])).sum::<f64>()
    };
    let (mut total_saved, mut total_mine, mut n, mut shorter) = (0.0, 0.0, 0, 0);
    let (mut plunge_total, mut plunge_same) = (0, 0);
    let started = std::time::Instant::now();
    let mut kinds = std::collections::BTreeMap::new();
    for file in files {
        let mut app = App::default();
        if app.open_project(&file).is_err() {
            continue;
        }
        for t in &app.doc.toolpaths {
            *kinds
                .entry(format!(
                    "{:?} {:?}",
                    t.op.order_choices.map(|c| (c.selection, c.left_to_right, c.bottom_to_top, c.grid, c.shortest)),
                    t.op.order
                ))
                .or_insert(0) += 1;
            let Some(c) = t.op.order_choices else { continue };
            // Only those whose shapes were all found: the others keep their saved moves.
            if c.selection || c.shortest || t.op.kind == crate::cam::toolpath::OpKind::Pocket || t.op.source.is_empty() {
                continue;
            }
            let Some(saved) = &t.kept_moves else { continue };
            let job =
                crate::cam::toolpath::JobSize { width: app.doc.job.width, height: app.doc.job.height, thickness: app.doc.job.thickness };
            let Ok(mine) = crate::cam::toolpath::generate(&t.op, app.doc.machine_on_job(), &job, None) else { continue };
            let (a, b) = (travel(saved), travel(&mine));
            total_saved += a;
            total_mine += b;
            n += 1;
            if b <= a + 1.0 {
                shorter += 1
            }
            // Plunges in turn: the first point of each cut after a rapid.
            let plunges = |m: &[crate::cam::toolpath::Move]| {
                m.windows(2).filter(|w| w[0].rapid && !w[1].rapid).map(|w| [w[1].p[0], w[1].p[1]]).collect::<Vec<_>>()
            };
            let (ps, pm) = (plunges(saved), plunges(&mine));
            let same = ps.iter().zip(&pm).filter(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1]) < 1.0).count();
            plunge_total += ps.len();
            plunge_same += same;
            if ps.len() > 3 && same * 2 < ps.len() {
                println!(
                    "{} | {} | {:?} | plunges {} same {} | saved {a:.0} burin {b:.0}",
                    file.file_name().unwrap().to_string_lossy(),
                    t.op.name,
                    t.op.kind,
                    ps.len(),
                    same
                );
                let show = |v: &[[f64; 2]]| v.iter().take(6).map(|p| format!("{:.0},{:.0}", p[0], p[1])).collect::<Vec<_>>().join(" ");
                println!("   saved {}\n   burin {}", show(&ps), show(&pm));
                println!(
                    "   first saved {:?} first burin {:?} home {:?} job {}x{} datum {:?}",
                    saved.first().map(|m| m.p),
                    mine.first().map(|m| m.p),
                    app.doc.machine.home,
                    app.doc.job.width,
                    app.doc.job.height,
                    app.doc.job.datum
                );
            }
        }
    }
    println!("plunges at the same place in turn: {plunge_same} of {plunge_total}");
    println!(
        "{n} toolpaths: saved {total_saved:.0} mm, burin {total_mine:.0} mm ({:+.1}%), {shorter} as short or shorter, in {:?}",
        (total_mine / total_saved - 1.0) * 100.0,
        started.elapsed()
    );
}

/// Groups go inside groups: New Group with a group chosen makes one inside it, New makes a tool
/// in it, and a group dragged onto another goes inside with everything it holds.
#[test]
fn tool_groups_can_hold_groups() {
    use crate::ui::panels::{group_paths, move_group};
    let mut tools = crate::cam::toolpath::default_tools();
    tools[0].group = "Roughing/Big".into();
    let mut groups = vec!["Finishing".to_string()];
    assert_eq!(group_paths(&groups, &tools), ["Finishing", "Roughing", "Roughing/Big"]);
    // Finishing goes inside Roughing; Roughing can't go inside its own Big.
    assert_eq!(move_group(&mut groups, &mut tools, "Finishing", "Roughing").as_deref(), Some("Roughing/Finishing"));
    assert_eq!(move_group(&mut groups, &mut tools, "Roughing", "Roughing/Big"), None);
    // Big, with its tool, goes to the top.
    assert_eq!(move_group(&mut groups, &mut tools, "Roughing/Big", "").as_deref(), Some("Big"));
    assert_eq!(tools[0].group, "Big");
    assert_eq!(group_paths(&groups, &tools), ["Big", "Roughing", "Roughing/Finishing"]);

    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().right_open = true;
    h.state_mut().open_tool_list(None);
    h.state_mut().tool_list.groups_edit = vec!["Roughing".into()];
    h.run();
    click(&mut h, "Roughing");
    assert_eq!(h.state().tool_list.group_picked.as_deref(), Some("Roughing"));
    click(&mut h, "New Group");
    h.get_all_by_value("New Group").next().unwrap().focus();
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.get_all_by_value("New Group").next().unwrap().type_text("Big");
    h.run();
    click(&mut h, "Apply");
    assert!(h.state().tool_list.groups_edit.contains(&"Roughing/Big".to_string()), "{:?}", h.state().tool_list.groups_edit);
    assert!(h.query_by_label("Big").is_some(), "shown inside Roughing");
    click(&mut h, "Big");
    click(&mut h, "New ...");
    let tools = h.state().tool_list.edit.clone().unwrap();
    assert_eq!(tools.last().unwrap().group, "Roughing/Big", "the new tool goes into the chosen group");
}

/// Export as 3D Clipart writes the whole model, every component in order; importing it or choosing it in the Clipart tab's folder brings them back together in the
/// middle of the job. With nothing in the model it refuses.
#[test]
fn the_model_goes_out_as_3d_clipart_and_comes_back() {
    let mut h = job_with_square([2.0, 2.0]);
    h.state_mut().export_3d_clipart();
    assert!(h.state_mut().message.take().is_some(), "nothing in the model: refused");
    let id = h.state().doc.vectors[0].id;
    h.state_mut().selected = vec![id];
    h.state_mut().open_shape_form(None);
    let LeftForm::Shape(f) = h.state().left.clone() else { panic!("the shape form") };
    h.state_mut().add_component(f);
    h.state_mut().left = LeftForm::None;
    h.state_mut().add_zero_plane();
    let cs = h.state().doc.components.clone();
    assert_eq!(cs.len(), 2);
    let text = crate::ui::model::modeltools::clip3d_text(&cs);
    let back = crate::ui::model::modeltools::read_clip3d(&text).unwrap();
    assert_eq!(back.len(), 2, "every component");
    assert_eq!(back[0].name, "Zero Plane", "in their order");
    let all: Vec<crate::geom::Path> = back.iter().flat_map(|c| c.paths.clone()).collect();
    let (lo, _) = crate::geom::bbox(&all).unwrap();
    assert!(lo[0].abs() < 1e-9 && lo[1].abs() < 1e-9, "kept from their corner");
    // A file of the first version, with one component, still reads.
    let old = serde_json::json!({ "burin_3dclip": 1, "component": cs[1] }).to_string();
    assert_eq!(crate::ui::model::modeltools::read_clip3d(&old).unwrap().len(), 1);
    assert!(crate::ui::model::modeltools::read_clip3d("{}").is_err());
    let dir = std::env::temp_dir().join(format!("burin-clip3d-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("dome.3dclip"), &text).unwrap();
    h.state_mut().import_3d_clipart(&dir.join("dome.3dclip")).unwrap();
    assert_eq!(h.state().doc.components.len(), 4);
    let (lo, hi) = crate::geom::bbox(&h.state().doc.components[2].paths).unwrap();
    let j = h.state().doc.job.clone();
    assert!(((lo[0] + hi[0]) / 2.0 - j.width / 2.0).abs() < 1e-9, "together in the middle of the job");
    assert_eq!(h.state().selected_comp, Some(3));
    // In a library folder of the Clipart tab, a click brings it in.
    h.state_mut().clipart.folders = vec![dir.clone()];
    h.state_mut().clipart.folder = 1;
    h.state_mut().clipart.tab = 0;
    h.state_mut().left_tab = crate::ui::app::LeftTab::Clipart;
    h.run();
    h.run();
    click(&mut h, "dome");
    assert_eq!(h.state().doc.components.len(), 6);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Joins in saved jobs come through into the imported toolpaths, one for each
/// stored move of that kind (`BURIN_JOBS` points at a folder of .crv3d jobs).
#[test]
#[ignore = "reads local files: set BURIN_JOBS=<folder of jobs> and run with --ignored"]
fn joins_come_in_from_saved_jobs() {
    let Ok(dir) = std::env::var("BURIN_JOBS") else { return };
    let mut files = Vec::new();
    let mut todo = vec![std::path::PathBuf::from(dir)];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                todo.push(p)
            } else if p.extension().is_some_and(|x| x == "crv3d") {
                files.push(p)
            }
        }
    }
    let (mut stored, mut kept) = (0, 0);
    for file in files {
        let bytes = std::fs::read(&file).unwrap();
        let pattern = [0x20u8, 0, 0, 0, crate::model3d::crv3d::JOIN_KIND as u8, 0, 0, 0];
        stored += bytes.windows(8).filter(|w| *w == pattern).count();
        let mut app = App::default();
        if app.open_project(&file).is_err() {
            continue;
        }
        kept += app.doc.toolpaths.iter().filter_map(|t| t.kept_moves.as_ref()).map(|m| m.iter().filter(|m| m.join).count()).sum::<usize>();
    }
    eprintln!("joins stored {stored}, brought in {kept}");
    assert!(kept > 0 && kept * 10 >= stored * 9, "{kept} of {stored}");
}

#[test]
fn the_version_shows_on_the_start_screen_and_in_about() {
    let version = env!("CARGO_PKG_VERSION");
    let mut h = harness();
    h.run();
    h.get_by_label_contains(&format!("Version {version}"));
    h.state_mut().about_open = true;
    h.run();
    h.get_by_label_contains(&format!("Burin {version} (OpenGL)"));
    h.get_by_label_contains("GNU GPL");
}

/// V-Carve with an end mill against saved jobs: BURIN_JOBS=<folder> cargo test vcarve_flat_against -- --ignored --nocapture
#[test]
#[ignore = "probe: set BURIN_JOBS=<folder of jobs> and run with --ignored; BURIN_ANY, BURIN_WHERE, BURIN_NEAR=<x,y> say more"]
fn vcarve_flat_against_saved_jobs() {
    let Ok(dir) = std::env::var("BURIN_JOBS") else { return };
    let mut files = Vec::new();
    let mut todo = vec![std::path::PathBuf::from(dir)];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                todo.push(p)
            } else if p.extension().is_some_and(|x| x == "crv3d") {
                files.push(p)
            }
        }
    }
    files.sort();
    for file in files {
        let mut app = App::default();
        if app.open_project(&file).is_err() {
            continue;
        }
        if std::env::var("BURIN_ANY").is_ok() {
            println!("  vectors {} paths {}", app.doc.vectors.len(), app.doc.vectors.iter().map(|v| v.paths.len()).sum::<usize>());
        }
        for t in &app.doc.toolpaths {
            if std::env::var("BURIN_ANY").is_ok() {
                println!("  op paths {} source {:?}", t.op.paths.len(), t.op.source);
            }
            if std::env::var("BURIN_WHERE").is_ok() {
                println!(
                    "  [{}] {:?} {} dia {:.2} angle {:.1} kept {}",
                    file.file_name().unwrap().to_string_lossy(),
                    t.op.kind,
                    t.op.name,
                    t.op.tool.dia,
                    t.op.tool.angle,
                    t.kept_moves.as_ref().map_or(0, |m| m.len())
                );
            }
            if t.op.kind != crate::cam::toolpath::OpKind::VCarve
                || (std::env::var("BURIN_ANY").is_err() && t.op.tool.angle >= crate::cam::toolpath::FLAT_TOOL_ANGLE)
            {
                continue;
            }
            let Some(saved) = &t.kept_moves else { continue };
            let op = t.op.clone();
            if std::env::var("BURIN_ANY").is_err() {
                assert!(op.clearance_tool.is_some(), "the import pairs the V-Carve with its clearing tool");
            }
            let mine = match crate::cam::toolpath::generate(
                &op,
                app.doc.machine_on_job(),
                &crate::cam::toolpath::JobSize { width: app.doc.job.width, height: app.doc.job.height, thickness: app.doc.job.thickness },
                None,
            ) {
                Ok(m) => m,
                Err(e) => {
                    println!("   error {e:?}");
                    Vec::new()
                }
            };
            let traces = |m: &[crate::cam::toolpath::Move]| -> Vec<f64> {
                let mut out = Vec::new();
                let mut len = 0.0;
                for w in m.windows(2) {
                    if !w[1].rapid {
                        len += (w[1].p[0] - w[0].p[0]).hypot(w[1].p[1] - w[0].p[1]);
                    } else if !w[0].rapid {
                        out.push(len);
                        len = 0.0;
                    }
                }
                if len > 0.0 {
                    out.push(len)
                }
                out
            };
            let (a, b) = (traces(saved), traces(&mine));
            let sum = |v: &[f64]| v.iter().sum::<f64>();
            let mut sa = a.clone();
            sa.sort_by(f64::total_cmp);
            let mut sb = b.clone();
            sb.sort_by(f64::total_cmp);
            println!(
                "{} | {} | saved {} traces {:.1} | burin {} traces {:.1}",
                file.file_name().unwrap().to_string_lossy(),
                t.op.name,
                a.len(),
                sum(&a),
                b.len(),
                sum(&b)
            );
            println!("   saved short {:?}", sa.iter().filter(|v| **v < 20.0).map(|v| format!("{v:.1}")).collect::<Vec<_>>());
            if std::env::var("BURIN_ANY").is_ok() {
                let zs = |m: &[crate::cam::toolpath::Move]| {
                    let mut h = std::collections::BTreeMap::new();
                    for v in m.iter().filter(|v| !v.rapid) {
                        *h.entry((v.p[2] * 2.0).round() as i64).or_insert(0usize) += 1;
                    }
                    h
                };
                let per = |m: &[crate::cam::toolpath::Move]| {
                    let mut out = Vec::new();
                    let mut cur: Vec<[f64; 3]> = Vec::new();
                    for w in m.windows(2) {
                        if !w[1].rapid {
                            if cur.is_empty() {
                                cur.push(w[0].p)
                            }
                            cur.push(w[1].p)
                        } else if !cur.is_empty() {
                            out.push(std::mem::take(&mut cur))
                        }
                    }
                    if !cur.is_empty() {
                        out.push(cur)
                    }
                    out
                };
                for (name, m) in [("saved", &saved[..]), ("burin", &mine[..])] {
                    for (k, c) in per(m).iter().enumerate().take(80) {
                        let len: f64 = c.windows(2).map(|q| (q[1][0] - q[0][0]).hypot(q[1][1] - q[0][1])).sum();
                        let flat = c
                            .windows(2)
                            .filter(|q| q[0][2] < -4.99 && q[1][2] < -4.99)
                            .map(|q| (q[1][0] - q[0][0]).hypot(q[1][1] - q[0][1]))
                            .sum::<f64>();
                        let zmax = c.iter().map(|p| p[2]).fold(f64::MIN, f64::max);
                        println!(
                            "   {name} {k}: len {len:.1} flat {flat:.1} zmax {zmax:.2} from ({:.1},{:.1}) n {}",
                            c[0][0],
                            c[0][1],
                            c.len()
                        );
                    }
                }
                if let Some(f) = crate::geom::Field::build(&t.op.paths, t.op.tool.dia, 900) {
                    for w in saved.windows(2) {
                        if !w[1].rapid && w[1].p[2] > -0.9 * t.op.flat_depth.max(0.1) {
                            println!(
                                "   high saved ({:.2},{:.2},{:.3}) d {:.2} prev ({:.2},{:.2},{:.3})",
                                w[1].p[0],
                                w[1].p[1],
                                w[1].p[2],
                                f.sample(w[1].p[0], w[1].p[1]),
                                w[0].p[0],
                                w[0].p[1],
                                w[0].p[2]
                            );
                        }
                    }
                }
                if let Ok(at) = std::env::var("BURIN_NEAR") {
                    let v: Vec<f64> = at.split(',').map(|x| x.parse().unwrap()).collect();
                    for (k, p) in t.op.paths.iter().enumerate() {
                        let near = p.pts.iter().map(|q| (q[0] - v[0]).hypot(q[1] - v[1])).fold(f64::MAX, f64::min);
                        if near < 4.0 {
                            println!(
                                "   path {k} closed {} n {} nearest {near:.2} area {:.1}",
                                p.closed,
                                p.pts.len(),
                                crate::geom::signed_area(&p.pts)
                            );
                            for q in p.pts.iter().filter(|q| (q[0] - v[0]).hypot(q[1] - v[1]) < 3.0) {
                                print!(" ({:.2},{:.2})", q[0], q[1]);
                            }
                            println!();
                        }
                    }
                }
                for m in mine.iter().filter(|m| !m.rapid && m.p[2] > -0.9 * t.op.flat_depth.max(0.1)) {
                    println!("   high burin ({:.2},{:.2},{:.3})", m.p[0], m.p[1], m.p[2]);
                }
                println!("   saved z/0.5 {:?}", zs(saved));
                println!("   burin z/0.5 {:?}", zs(&mine));
                println!(
                    "   tool {} dia {:.2} angle {:.1} flat {:.3} step {:.3} clear {:?} clear_flat {}",
                    t.op.tool.name,
                    t.op.tool.dia,
                    t.op.tool.angle,
                    t.op.flat_depth,
                    t.op.stepover,
                    t.op.clearance_tool.as_ref().map(|c| c.dia),
                    t.op.clear_flat
                );
            }
            println!("   burin short {:?}", sb.iter().filter(|v| **v < 20.0).map(|v| format!("{v:.1}")).collect::<Vec<_>>());
            if std::env::var("BURIN_WHERE").is_ok() {
                let f = crate::geom::Field::build(&t.op.paths, t.op.tool.dia, 900).unwrap();
                for k in 0..12 {
                    let lv = 1.0 + 0.8 * k as f64;
                    let c = f.contours(lv);
                    let len: f64 = c.iter().map(|r| r.windows(2).map(|q| (q[1][0] - q[0][0]).hypot(q[1][1] - q[0][1])).sum::<f64>()).sum();
                    println!("   level {lv:.1}: {} rings {len:.1}", c.len());
                }
                let (lo, hi) = crate::geom::bbox(&t.op.paths).unwrap();
                println!("   paths {} box {:?} {:?}", t.op.paths.len(), lo, hi);
                for p in &t.op.paths {
                    let (a, b) = crate::geom::bbox(std::slice::from_ref(p)).unwrap();
                    println!(
                        "     closed {} n {} area {:.1} box {:.1},{:.1} {:.1}x{:.1}",
                        p.closed,
                        p.pts.len(),
                        crate::geom::signed_area(&p.pts),
                        a[0],
                        a[1],
                        b[0] - a[0],
                        b[1] - a[1]
                    );
                }
                let mut best = (0.0f32, 0usize);
                for (i, v) in f.d.iter().enumerate() {
                    if *v > best.0 {
                        best = (*v, i)
                    }
                }
                println!(
                    "   max d {:.2} at {:.1},{:.1}",
                    best.0,
                    f.x0 + (best.1 % f.nx) as f64 * f.cell,
                    f.y0 + (best.1 / f.nx) as f64 * f.cell
                );
                println!("   clearance {:?}", t.op.clearance_tool.as_ref().map(|c| (c.name.clone(), c.dia, c.stepover)));
                println!(
                    "   cell {:.3} reach {:.3} op step {:.3} tool step {:.3} flat {:.3} allow {:.3}",
                    f.cell,
                    t.op.tool.dia / 2.0,
                    t.op.stepover,
                    t.op.tool.stepover,
                    t.op.flat_depth,
                    t.op.allowance
                );
                let mut cur: Vec<[f64; 3]> = Vec::new();
                for w in saved.windows(2) {
                    if !w[1].rapid {
                        if cur.is_empty() {
                            cur.push(w[0].p)
                        }
                        cur.push(w[1].p)
                    } else if !cur.is_empty() {
                        let len: f64 = cur.windows(2).map(|q| (q[1][0] - q[0][0]).hypot(q[1][1] - q[0][1])).sum();
                        if len < 20.0 {
                            let ds: Vec<String> = cur
                                .iter()
                                .step_by((cur.len() / 6).max(1))
                                .map(|p| format!("({:.2},{:.2}) d{:.2}", p[0], p[1], f.sample(p[0], p[1])))
                                .collect();
                            println!("   piece {len:.1}: {}", ds.join(" "));
                        }
                        cur.clear();
                    }
                }
            }
        }
    }
}

/// The test drawing made for the person to run through their CAM program reads back whole: 15 holes
/// from 4.8 to 7.6 mm across, and 5 closed shapes for the V-Carve test. (The folder stays out of
/// the repository; without it the test says it was skipped.)
#[test]
fn the_test_drawing_reads_back() {
    let Some(file) = local_job("01-entrees-et-vcarve.dxf") else { return };
    let text = std::fs::read_to_string(&file).unwrap();
    let paths = crate::geom::dxf_read(&text);
    assert_eq!(paths.len(), 20);
    assert!(paths.iter().all(|p| p.closed));
    let mut holes: Vec<f64> = paths
        .iter()
        .filter_map(|p| {
            let (lo, hi) = crate::geom::bbox(std::slice::from_ref(p)).unwrap();
            (hi[1] > 95.0).then_some(hi[0] - lo[0])
        })
        .collect();
    holes.sort_by(f64::total_cmp);
    assert_eq!(holes.len(), 15);
    assert!((holes[0] - 4.8).abs() < 0.02 && (holes[14] - 7.6).abs() < 0.02, "{holes:?}");
    // The rest of the series reads back too, every shape closed, as many as were drawn.
    let dir = file.parent().unwrap();
    for (name, count) in [("02-rampes.dxf", 6), ("03-attaches.dxf", 3), ("04-poche-balayage.dxf", 3), ("05-poche-ilots.dxf", 4)] {
        let text = std::fs::read_to_string(dir.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        let paths = crate::geom::dxf_read(&text);
        assert_eq!(paths.len(), count, "{name}");
        assert!(paths.iter().all(|p| p.closed), "{name}");
    }
}

/// Every toolpath of the projects in a folder, made again and compared with the saved moves, in
/// XY and with depths: BURIN_SERIES=<folder> cargo test series_against_saved -- --ignored --nocapture
#[test]
#[ignore = "probe: set BURIN_SERIES=<folder of jobs> and run with --ignored; BURIN_DIST, BURIN_NEAR, BURIN_PTS, BURIN_AT, BURIN_ALL, BURIN_COVER, BURIN_FAR say more"]
fn series_against_saved_projects() {
    let Ok(dir) = std::env::var("BURIN_SERIES") else { return };
    let mut files: Vec<_> =
        std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "crv3d")).collect();
    files.sort();
    use crate::cam::toolpath::Move;
    let traces = |m: &[Move]| -> Vec<Vec<[f64; 3]>> {
        let mut out = Vec::new();
        let mut cur: Vec<[f64; 3]> = Vec::new();
        for w in m.windows(2) {
            if !w[1].rapid && w[1].p[2] < -1e-6 && w[0].p[2] < -1e-6 {
                if cur.is_empty() {
                    cur.push(w[0].p)
                }
                cur.push(w[1].p);
            } else if !cur.is_empty() {
                out.push(std::mem::take(&mut cur))
            }
        }
        if !cur.is_empty() {
            out.push(cur)
        }
        out
    };
    let seg_xy = |p: [f64; 3], tr: &[Vec<[f64; 3]>]| -> f64 {
        let mut best = f64::MAX;
        for t in tr {
            for w in t.windows(2) {
                let (a, b) = (w[0], w[1]);
                let d = [b[0] - a[0], b[1] - a[1]];
                let l2 = d[0] * d[0] + d[1] * d[1];
                let k = if l2 > 0.0 { (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / l2).clamp(0.0, 1.0) } else { 0.0 };
                best = best.min((p[0] - a[0] - d[0] * k).hypot(p[1] - a[1] - d[1] * k));
            }
        }
        best
    };
    let seg_d = |p: [f64; 3], tr: &[Vec<[f64; 3]>]| -> f64 {
        let mut best = f64::MAX;
        for t in tr {
            for w in t.windows(2) {
                let (a, b) = (w[0], w[1]);
                let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let l2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
                let k = if l2 > 0.0 {
                    (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1] + (p[2] - a[2]) * d[2]) / l2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                best = best
                    .min(((p[0] - a[0] - d[0] * k).powi(2) + (p[1] - a[1] - d[1] * k).powi(2) + (p[2] - a[2] - d[2] * k).powi(2)).sqrt());
            }
        }
        best
    };
    for file in files {
        let mut app = App::default();
        if let Err(e) = app.open_project(&file) {
            println!("## {}: {e}", file.display());
            continue;
        }
        println!(
            "## {} — job {}x{}x{} shapes {}",
            file.file_name().unwrap().to_string_lossy(),
            app.doc.job.width,
            app.doc.job.height,
            app.doc.job.thickness,
            app.doc.vectors.len()
        );
        for t in &app.doc.toolpaths {
            let o = &t.op;
            println!("== {:?} '{}' tool '{}' kind {:?} dia {:.3} angle {:.1} step {:.2} cut {:.3} pass {:.3} side {:?} ramp {} {:?} {:.2} tabs {} n{} len {:.2} thick {:.2} raster {} angle {:.0} profile {:?} climb {} lead {} {:.2} flat {:.2} clear {:?} sources {}",
                o.kind, o.name, o.tool.name, o.tool.kind, o.tool.dia, o.tool.angle, o.tool.stepover, o.cut_depth, o.tool.pass_depth, o.side, o.ramp, o.ramp_kind, o.ramp_distance, o.tabs, o.tab_count, o.tab_length, o.tab_thickness, o.raster, o.raster_angle, o.profile_pass, o.climb, o.lead, o.lead_distance, o.flat_depth, o.clearance_tool.as_ref().map(|c| c.dia), o.source.len());
            let Some(saved) = &t.kept_moves else { continue };
            let mine = match crate::cam::toolpath::generate(
                o,
                app.doc.machine_on_job(),
                &crate::cam::toolpath::JobSize { width: app.doc.job.width, height: app.doc.job.height, thickness: app.doc.job.thickness },
                None,
            ) {
                Ok(m) => m,
                Err(e) => {
                    println!(
                        "   burin error: {e} (paths {}, closed {}, source ids {:?})",
                        o.paths.len(),
                        o.paths.iter().filter(|p| p.closed).count(),
                        &o.source[..o.source.len().min(5)]
                    );
                    for id in &o.source {
                        if let Some(v) = app.doc.vectors.iter().find(|v| v.id == *id) {
                            println!("     source {id}: {} paths box {:?}", v.paths.len(), crate::geom::bbox(&v.paths));
                        }
                    }
                    let xs: Vec<[f64; 3]> = saved.iter().filter(|m| !m.rapid && m.p[2] < 0.0).map(|m| m.p).collect();
                    let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
                    for q in &xs {
                        lo = [lo[0].min(q[0]), lo[1].min(q[1])];
                        hi = [hi[0].max(q[0]), hi[1].max(q[1])];
                    }
                    println!("     saved moves box {lo:?} {hi:?}");
                    for t in traces(saved) {
                        let (mut a, mut b) = ([f64::MAX; 2], [f64::MIN; 2]);
                        for q in &t {
                            a = [a[0].min(q[0]), a[1].min(q[1])];
                            b = [b[0].max(q[0]), b[1].max(q[1])];
                        }
                        println!("     trace {:.1},{:.1} {:.1},{:.1} n {}", a[0], a[1], b[0], b[1], t.len());
                    }
                    for id in &o.source {
                        if let Some(v) = app.doc.vectors.iter().find(|v| v.id == *id) {
                            for p in &v.paths {
                                let (a, b) = crate::geom::bbox(std::slice::from_ref(p)).unwrap();
                                println!("     shape {id} {:.1},{:.1} {:.1},{:.1}", a[0], a[1], b[0], b[1]);
                            }
                        } else {
                            println!("     shape {id} missing");
                        }
                    }
                    Vec::new()
                }
            };
            let (a, b) = (traces(saved), traces(&mine));
            let len = |tr: &[Vec<[f64; 3]>]| {
                tr.iter()
                    .map(|t| t.windows(2).map(|w| ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2)).sqrt()).sum::<f64>())
                    .sum::<f64>()
            };
            let fa: Vec<f64> = a.iter().flat_map(|t| t.iter().map(|p| seg_d(*p, &b))).collect();
            let fb: Vec<f64> = b.iter().flat_map(|t| t.iter().map(|p| seg_d(*p, &a))).collect();
            let xa: Vec<f64> = a.iter().flat_map(|t| t.iter().map(|p| seg_xy(*p, &b))).collect();
            let xb: Vec<f64> = b.iter().flat_map(|t| t.iter().map(|p| seg_xy(*p, &a))).collect();
            let worst = |v: &[f64]| v.iter().cloned().fold(0.0, f64::max);
            let over2 = |v: &[f64], lim: f64| v.iter().filter(|d| **d > lim).count();
            if std::env::var("BURIN_DIST").is_ok() {
                if let Some(f) = crate::geom::Field::build(&o.paths, o.tool.dia, 900) {
                    for (nm, tr) in [("saved", &a), ("burin", &b)] {
                        let mut h = std::collections::BTreeMap::new();
                        for t in tr.iter() {
                            for p in t {
                                *h.entry((f.sample(p[0], p[1]) * 10.0).round() as i64).or_insert(0usize) += 1;
                            }
                        }
                        let v: Vec<String> = h.iter().take(12).map(|(k, n)| format!("{:.1}:{n}", *k as f64 / 10.0)).collect();
                        println!("     {nm} distance from the outline {}", v.join(" "));
                    }
                }
            }
            if let Ok(at) = std::env::var("BURIN_NEAR") {
                let v: Vec<f64> = at.split(',').map(|x| x.parse().unwrap()).collect();
                for (k, p) in o.paths.iter().enumerate() {
                    let near = p.pts.iter().map(|q| (q[0] - v[0]).hypot(q[1] - v[1])).fold(f64::MAX, f64::min);
                    if near < 5000.0 {
                        let (lo, hi) = crate::geom::bbox(std::slice::from_ref(p)).unwrap();
                        println!(
                            "     path {k} closed {} n {} near {near:.2} box {lo:?} {hi:?} first {:?}",
                            p.closed,
                            p.pts.len(),
                            &p.pts[..p.pts.len().min(4)]
                        );
                        if std::env::var("BURIN_PTS").is_ok() && near < 5.0 {
                            let n = p.pts.len();
                            for (i, q) in p.pts.iter().enumerate() {
                                if (q[0] - v[0]).hypot(q[1] - v[1]) < 4.0 {
                                    let (a, b) = (p.pts[(i + n - 1) % n], p.pts[(i + 1) % n]);
                                    let t = ((q[0] - a[0]) * (b[1] - q[1]) - (q[1] - a[1]) * (b[0] - q[0]))
                                        .atan2((q[0] - a[0]) * (b[0] - q[0]) + (q[1] - a[1]) * (b[1] - q[1]))
                                        .to_degrees();
                                    println!(
                                        "       pt {i} ({:.3},{:.3}) turn {t:.1} seg {:.3}",
                                        q[0],
                                        q[1],
                                        (b[0] - q[0]).hypot(b[1] - q[1])
                                    );
                                }
                            }
                        }
                    }
                }
                println!("     paths {} source {:?}", o.paths.len(), o.source);
                for t in traces(saved) {
                    let (mut a, mut b) = ([f64::MAX; 2], [f64::MIN; 2]);
                    for q in &t {
                        a = [a[0].min(q[0]), a[1].min(q[1])];
                        b = [b[0].max(q[0]), b[1].max(q[1])];
                    }
                    println!("     saved trace {:.2},{:.2} {:.2},{:.2} n {} z {:.2}", a[0], a[1], b[0], b[1], t.len(), t[0][2]);
                }
            }
            if let Ok(at) = std::env::var("BURIN_AT") {
                let v: Vec<f64> = at.split(',').map(|x| x.parse().unwrap()).collect();
                for (nm, tr) in [("saved", &a), ("burin", &b)] {
                    for t in tr.iter() {
                        if t.iter().any(|p| (p[0] - v[0]).hypot(p[1] - v[1]) < 4.0) {
                            let pts: Vec<String> = t
                                .iter()
                                .take(if std::env::var("BURIN_ALL").is_ok() { 400 } else { 8 })
                                .map(|p| format!("({:.3},{:.3},{:.2})", p[0], p[1], p[2]))
                                .collect();
                            println!("     {nm} trace n {} starts {}", t.len(), pts.join(" "));
                            break;
                        }
                    }
                }
            }
            // Wood the saved cut's tool takes away that Burin's doesn't, depth by depth: points on the
            // edge of the saved tool, every 0.5 mm along its path, further than the tool's
            // radius from Burin's path at that depth.
            if std::env::var("BURIN_COVER").is_ok() {
                let r = o.tool.dia / 2.0;
                let mut zs: Vec<f64> = a.iter().flatten().map(|p| p[2]).collect();
                zs.sort_by(f64::total_cmp);
                zs.dedup_by(|x, y| (*x - *y).abs() < 1e-3);
                let (mut worst, mut missed, mut tried) = ((0.0f64, [0.0; 3]), 0usize, 0usize);
                for z in zs {
                    let runs = |tr: &[Vec<[f64; 3]>]| -> Vec<Vec<[f64; 3]>> {
                        let mut out = Vec::new();
                        for t in tr {
                            let mut run = Vec::new();
                            for p in t {
                                if (p[2] - z).abs() < 1e-3 {
                                    run.push(*p);
                                } else if !run.is_empty() {
                                    out.push(std::mem::take(&mut run));
                                }
                            }
                            if !run.is_empty() {
                                out.push(run);
                            }
                        }
                        out
                    };
                    let (sa, sb) = (runs(&a), runs(&b));
                    for t in &sa {
                        for w in t.windows(2) {
                            let len = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
                            let n = (len / 0.5).ceil().max(1.0) as usize;
                            for k in 0..n {
                                let c = [
                                    w[0][0] + (w[1][0] - w[0][0]) * k as f64 / n as f64,
                                    w[0][1] + (w[1][1] - w[0][1]) * k as f64 / n as f64,
                                ];
                                for j in 0..16 {
                                    let ang = j as f64 * std::f64::consts::TAU / 16.0;
                                    let q = [c[0] + (r - 0.02) * ang.cos(), c[1] + (r - 0.02) * ang.sin(), z];
                                    // Only wood the saved tool reaches nowhere else is counted once.
                                    tried += 1;
                                    let d = seg_xy(q, &sb) - r;
                                    if d > 0.01 {
                                        missed += 1;
                                        if d > worst.0 {
                                            worst = (d, q);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                println!("     cover: {missed} of {tried} edge points of the saved cut further than the radius from Burin's, worst {:.3} at ({:.3},{:.3},{:.3})", worst.0, worst.1[0], worst.1[1], worst.1[2]);
            }
            if std::env::var("BURIN_FAR").is_ok() {
                for t in &a {
                    for p in t {
                        let d = seg_xy(*p, &b);
                        if d > 0.05 {
                            println!("     far saved ({:.3},{:.3},{:.3}) {d:.3}", p[0], p[1], p[2]);
                        }
                    }
                }
            }
            println!(
                "   XY only: saved→burin worst {:.3} (>0.05: {}) | burin→saved worst {:.3} (>0.05: {})",
                worst(&xa),
                over2(&xa, 0.05),
                worst(&xb),
                over2(&xb, 0.05)
            );
            let over = |v: &[f64], lim: f64| v.iter().filter(|d| **d > lim).count();
            println!("   saved {} traces {:.1} mm, {} pts | burin {} traces {:.1} mm, {} pts | saved→burin worst {:.3} (>{:.2}: {}) | burin→saved worst {:.3} (>{:.2}: {})",
                a.len(), len(&a), fa.len(), b.len(), len(&b), fb.len(), worst(&fa), 0.05, over(&fa, 0.05), worst(&fb), 0.05, over(&fb, 0.05));
        }
    }
}

/// A centred word on one of the person's plates (text set to 2, the middle): its contour, cut on the
/// letters, follows them once they're read where the saved job puts them, so it isn't shown as
/// needing Recalculate, and Burin's cut lies on the saved one. (The job stays out of the
/// repository; without it the test says it was skipped.)
#[test]
fn a_centred_text_is_cut_where_the_saved_job_cut_it() {
    let Some(file) = local_job("texte-centre.crv3d") else { return };
    let mut app = App::default();
    app.open_project(&file).unwrap();
    // The contour cut on the word: on its lines, 1 mm deep.
    let t = app
        .doc
        .toolpaths
        .iter()
        .find(|t| {
            t.op.kind == crate::cam::toolpath::OpKind::Profile
                && t.op.side == crate::cam::toolpath::Side::On
                && (t.op.cut_depth - 1.0).abs() < 1e-6
        })
        .unwrap();
    assert!(t.op.paths.len() >= 9, "the contour lost its letters");
    let saved = t.kept_moves.as_ref().unwrap();
    let mine = crate::cam::toolpath::generate(
        &t.op,
        app.doc.machine_on_job(),
        &crate::cam::toolpath::JobSize { width: app.doc.job.width, height: app.doc.job.height, thickness: app.doc.job.thickness },
        None,
    )
    .unwrap();
    let cut: Vec<[f64; 2]> = mine.windows(2).filter(|w| !w[1].rapid && w[1].p[2] < 0.0).map(|w| [w[1].p[0], w[1].p[1]]).collect();
    for m in saved.iter().filter(|m| !m.rapid && m.p[2] < 0.0) {
        let near = cut.windows(2).map(|w| crate::geom::dist2_seg([m.p[0], m.p[1]], w[0], w[1])).fold(f64::MAX, f64::min).sqrt();
        assert!(
            near < 0.05 || cut.iter().any(|q| (q[0] - m.p[0]).hypot(q[1] - m.p[1]) < 0.05),
            "a saved cut point {:?} is {near:.3} from Burin's",
            m.p
        );
    }
}

/// The 60 plate's two groups of 12 holes: their shapes carry no layer's mark in their heads,
/// and their circles are drawn with few points. The contour on them finds every hole, and its
/// leads go straight to the holes' middles as the saved ones do: every saved cut lies on
/// Burin's. (The job stays out of the repository; without it the test says it was skipped.)
#[test]
fn grouped_holes_are_found_and_led_into_as_in_the_saved_job() {
    let Some(file) = local_job("trous-en-groupe.crv3d") else { return };
    let mut app = App::default();
    app.open_project(&file).unwrap();
    // The contour round the holes: inside, 13.5 mm deep in passes of 2.
    let t = app
        .doc
        .toolpaths
        .iter()
        .find(|t| {
            t.op.kind == crate::cam::toolpath::OpKind::Profile
                && t.op.side == crate::cam::toolpath::Side::Inside
                && (t.op.cut_depth - 13.5).abs() < 1e-6
                && (t.op.tool.pass_depth - 2.0).abs() < 1e-6
        })
        .unwrap();
    let saved = t.kept_moves.as_ref().unwrap();
    let mine = crate::cam::toolpath::generate(
        &t.op,
        app.doc.machine_on_job(),
        &crate::cam::toolpath::JobSize { width: app.doc.job.width, height: app.doc.job.height, thickness: app.doc.job.thickness },
        None,
    )
    .unwrap();
    let cut: Vec<[f64; 2]> = mine.iter().filter(|m| !m.rapid && m.p[2] < 0.0).map(|m| [m.p[0], m.p[1]]).collect();
    let mut worst = 0f64;
    for m in saved.iter().filter(|m| !m.rapid && m.p[2] < 0.0) {
        let near = cut.windows(2).map(|w| crate::geom::dist2_seg([m.p[0], m.p[1]], w[0], w[1])).fold(f64::MAX, f64::min).sqrt();
        worst = worst.max(near);
    }
    assert!(worst < 0.05, "a saved cut lies {worst:.3} from Burin's");
}

/// In the web version, a chosen file is opened on the frame after the note saying so is drawn.
#[test]
fn a_chosen_file_is_opened_after_the_note() {
    let mut h = harness();
    h.run();
    h.state_mut().web_opening.push(std::path::PathBuf::from("/nowhere/plaque.crv3d"));
    h.step();
    h.step();
    h.get_by_label("Opening plaque.crv3d...");
    assert_eq!(h.state().web_opening.len(), 1, "not opened before the note is seen");
    h.step();
    h.step();
    assert!(h.state().web_opening.is_empty(), "taken to be opened");
}

/// Which saved contours show as needing Recalculate when opened, because their moves were made
/// from other shapes: BURIN_JOBS=<folder> cargo test contours_behind_on_open -- --ignored --nocapture
#[test]
#[ignore = "probe: set BURIN_JOBS=<folder of jobs> and run with --ignored"]
fn contours_behind_on_open_in_saved_jobs() {
    let Ok(dir) = std::env::var("BURIN_JOBS") else { return };
    let mut files = Vec::new();
    let mut todo = vec![std::path::PathBuf::from(dir)];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                todo.push(p)
            } else if p.extension().is_some_and(|x| x == "crv3d") {
                files.push(p)
            }
        }
    }
    files.sort();
    let (mut contours, mut behind) = (0, 0);
    for file in files {
        let mut app = App::default();
        if app.open_project(&file).is_err() {
            continue;
        }
        let late: Vec<String> = app.follow_tasks().into_iter().map(|(i, _)| app.doc.toolpaths[i].op.name.clone()).collect();
        contours += app
            .doc
            .toolpaths
            .iter()
            .filter(|t| matches!(t.op.kind, crate::cam::toolpath::OpKind::Profile) && !t.op.source.is_empty())
            .count();
        behind += late.len();
        if !late.is_empty() {
            println!("{}: {:?}", file.file_name().unwrap().to_string_lossy(), late);
        }
    }
    println!("{behind} of {contours} contours made from their shapes are behind");
}

/// The parts come out one file each, named after the drawing's piece, as closed solids: in the STL
/// every edge is met once each way, and the volume is the square less the pocket and the hole.
#[test]
fn a_machined_part_comes_out_as_a_closed_solid_named_after_its_piece() {
    let a = part_with_pocket_and_hole();
    let files = a.carved_piece_files_as("pieces", false);
    let names: Vec<&str> = files.iter().map(|(f, _)| f.as_str()).collect();
    assert_eq!(names, ["pieces-Couvercle"], "the part only, not the waste around it");
    let stl = &files[0].1;
    let n = u32::from_le_bytes(stl[80..84].try_into().unwrap()) as usize;
    assert_eq!(stl.len(), 84 + n * 50);
    let mut edges: std::collections::HashMap<([u32; 3], [u32; 3]), i32> = std::collections::HashMap::new();
    let mut volume = 0.0f64;
    for t in 0..n {
        let at = 84 + t * 50 + 12;
        let p: Vec<[f32; 3]> = (0..3)
            .map(|k| std::array::from_fn(|j| f32::from_le_bytes(stl[at + k * 12 + j * 4..at + k * 12 + j * 4 + 4].try_into().unwrap())))
            .collect();
        let (a, b, c) = (p[0].map(f64::from), p[1].map(f64::from), p[2].map(f64::from));
        volume += (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6.0;
        for k in 0..3 {
            let (u, v) = (p[k].map(f32::to_bits), p[(k + 1) % 3].map(f32::to_bits));
            let key = if u < v { (u, v) } else { (v, u) };
            *edges.entry(key).or_default() += if u < v { 1 } else { -1 };
        }
    }
    assert!(edges.values().all(|v| *v == 0), "closed, its faces turned the same way");
    // The square, less the pocket and the drilled hole (the drill's size; its circle a polygon close to it).
    let r = a.doc.toolpaths[2].op.tool.dia / 2.0;
    let expected = 20.0 * 20.0 * 10.0 - 6.0 * 6.0 * 3.0 - std::f64::consts::PI * r * r * 10.0;
    assert!((volume - expected).abs() < 0.01 * expected, "volume {volume:.1} against {expected:.1}");
}

/// The same part as a SolidCraft design, when SolidCraft is on this computer: one closed body
/// named after its piece, its volume the square less the pocket and the hole, the hole a true
/// cylinder, the thickness and the pocket's depth parameters to change.
#[test]
fn a_machined_part_comes_out_as_a_solidcraft_design() {
    let a = part_with_pocket_and_hole();
    let script = a.solidcraft_script().unwrap();
    let Some(_) = crate::ui::solidcraft::command_line() else { return };
    let folder = std::env::temp_dir().join(format!("burin-sc-test-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let design = folder.join("part.sc");
    crate::ui::solidcraft::write_design(&script, &design).unwrap();
    let out = crate::ui::solidcraft::command_line().unwrap().arg("eval").arg("--in").arg(&design).output().unwrap();
    let _ = std::fs::remove_dir_all(&folder);
    let text = String::from_utf8_lossy(&out.stdout);
    let measured: serde_json::Value = serde_json::from_str(&text[text.find('{').unwrap()..]).unwrap();
    let bodies = measured["bodies"].as_array().unwrap();
    assert_eq!(bodies.len(), 1, "{measured}");
    let body = &bodies[0];
    assert_eq!(body["name"], "Couvercle");
    assert_eq!(body["closed"], true);
    assert_eq!(body["face_types"]["cylinder"], 1, "the drilled hole is round");
    let r = a.doc.toolpaths[2].op.tool.dia / 2.0;
    let expected = 20.0 * 20.0 * 10.0 - 6.0 * 6.0 * 3.0 - std::f64::consts::PI * r * r * 10.0;
    let volume = body["volume_mm3"].as_f64().unwrap();
    assert!((volume - expected).abs() < 0.001 * expected, "volume {volume:.1} against {expected:.1}");
    let names: Vec<&str> = measured["params"].as_array().unwrap().iter().filter_map(|p| p["name"].as_str()).collect();
    assert_eq!(names, ["thickness", "depth_1"]);
}

/// For trying a whole job by hand: `BURIN_SC_JOB=job.crv3d BURIN_SC_OUT=parts.json cargo test
/// --release a_job_as_a_solidcraft_script -- --ignored` writes its SolidCraft script.
#[test]
#[ignore = "probe: set BURIN_SC_JOB=<job file or starter> and BURIN_SC_OUT=<file to write> and run with --ignored"]
fn a_job_as_a_solidcraft_script() {
    let (Some(job), Some(out)) = (std::env::var_os("BURIN_SC_JOB"), std::env::var_os("BURIN_SC_OUT")) else { return };
    let mut app = App::default();
    // `coaster`, `plaque` or `box`: one of the starters instead of a file.
    match job.to_str() {
        Some("coaster") => app.load_starter(crate::ui::starters::Starter::Coaster),
        Some("plaque") => app.load_starter(crate::ui::starters::Starter::Plaque),
        Some("box") => app.load_starter(crate::ui::starters::Starter::BoxPanels),
        _ => app.open_project(std::path::Path::new(&job)).unwrap(),
    }
    let script = app.solidcraft_script().unwrap();
    std::fs::write(out, serde_json::to_vec_pretty(&script).unwrap()).unwrap();
    for (name, stl) in app.carved_piece_files_as("parts", false) {
        let n = u32::from_le_bytes(stl[80..84].try_into().unwrap()) as usize;
        let mut volume = 0.0f64;
        for t in 0..n {
            let at = 84 + t * 50 + 12;
            let p: Vec<[f64; 3]> = (0..3)
                .map(|k| {
                    std::array::from_fn(|j| {
                        f32::from_le_bytes(stl[at + k * 12 + j * 4..at + k * 12 + j * 4 + 4].try_into().unwrap()) as f64
                    })
                })
                .collect();
            let (a, b, c) = (p[0], p[1], p[2]);
            volume += (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6.0;
        }
        eprintln!("STL {name} volume {volume:.0}");
    }
}

/// The same part as a STEP solid: a closed shell of faces in millimetres, the drilled hole a
/// cylinder bounded by true circles, every edge met by two faces, once each way.
#[test]
fn a_machined_part_comes_out_as_a_step_solid() {
    let a = part_with_pocket_and_hole();
    let files = a.carved_piece_files_as("pieces", true);
    assert_eq!(files.len(), 1);
    let (name, bytes) = &files[0];
    let text = String::from_utf8(bytes.clone()).unwrap();
    assert!(text.starts_with("ISO-10303-21;") && text.trim_end().ends_with("END-ISO-10303-21;"));
    assert!(text.contains("CLOSED_SHELL") && text.contains(&format!("MANIFOLD_SOLID_BREP('{name}'")));
    assert!(text.contains("SI_UNIT(.MILLI.,.METRE.)"));
    // Top, pocket floor, underside, four sides, four pocket walls, and the hole in two halves,
    // each wall from top to bottom though the pocket's floor is a level between.
    assert_eq!(text.matches("CYLINDRICAL_SURFACE(").count(), 2, "the hole a cylinder, in two halves");
    assert_eq!(text.matches("ADVANCED_FACE(").count(), 3 + 4 + 4 + 2);
    assert_eq!(text.matches("CIRCLE(").count(), 4, "two half circles at the top, two at the bottom");
    let mut uses: std::collections::HashMap<&str, i32> = std::collections::HashMap::new();
    let mut count: std::collections::HashMap<&str, i32> = std::collections::HashMap::new();
    for line in text.lines().filter(|l| l.contains("ORIENTED_EDGE")) {
        let inside = line.split("ORIENTED_EDGE('',*,*,").nth(1).unwrap();
        let (edge, way) = inside.split_once(',').unwrap();
        *uses.entry(edge).or_default() += if way.starts_with(".T.") { 1 } else { -1 };
        *count.entry(edge).or_default() += 1;
    }
    let curves = text.matches("EDGE_CURVE(").count();
    assert_eq!(count.len(), curves, "every edge in use");
    assert!(count.values().all(|v| *v == 2) && uses.values().all(|v| *v == 0), "every edge met by two faces, once each way");
}

/// All the parts in one STEP assembly, each a product of its own used once by the assembly, so a
/// CAD program opens them as separate components.
#[test]
fn the_parts_come_out_together_as_one_step_assembly() {
    let a = part_with_pocket_and_hole();
    let text = String::from_utf8(a.carved_assembly_step("pieces").unwrap()).unwrap();
    assert!(text.starts_with("ISO-10303-21;"));
    assert_eq!(text.matches("NEXT_ASSEMBLY_USAGE_OCCURRENCE(").count(), 1);
    assert_eq!(text.matches("MANIFOLD_SOLID_BREP(").count(), 1);
    assert!(text.contains("PRODUCT('pieces','pieces'") && text.contains("PRODUCT('pieces-Couvercle'"));
    assert!(text.contains("CONTEXT_DEPENDENT_SHAPE_REPRESENTATION("));
}

/// Ctrl+C and Ctrl+V as the window library sends them on a computer: a copy event, then a paste
/// event carrying the computer's clipboard text (it sends nothing for Ctrl+V when that clipboard
/// has no text, so Burin puts the shapes there as an SVG drawing when it copies). The copy goes
/// out to the computer's clipboard, the paste makes a second shape, and an SVG drawing from
/// another program comes in as shapes where it was drawn.
#[test]
fn copy_and_paste_work_through_the_computers_clipboard() {
    let mut h = job_with_square([5.0, 5.0]);
    h.event(egui::Event::Copy);
    h.run();
    assert_eq!(h.state().clipboard.len(), 1, "copied");
    let sent = h.state().clipboard_sent.clone().expect("put on the computer's clipboard");
    assert!(sent.contains("<svg") && h.state().clipboard_out.is_none(), "handed over at the end of the frame");
    assert!(crate::import::svg::read(&sent, 1.0).is_ok_and(|d| d.objects.len() == 1));
    h.event(egui::Event::Paste(sent));
    h.run();
    assert_eq!(h.state().doc.vectors.len(), 2, "pasted Burin's own copy");
    let other = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20in" height="20in" viewBox="0 0 20 20"><rect x="1" y="1" width="3" height="2"/></svg>"#;
    h.event(egui::Event::Paste(other.into()));
    h.run();
    assert_eq!(h.state().doc.vectors.len(), 3, "another program's drawing");
    let (lo, hi) = crate::geom::bbox(&h.state().doc.vectors[2].paths).unwrap();
    assert!((hi[0] - lo[0] - 3.0).abs() < 1e-6 && (hi[1] - lo[1] - 2.0).abs() < 1e-6, "{lo:?} {hi:?}");
    // A picture on the clipboard is still Ctrl+V: Burin's copy is pasted.
    h.event(egui::Event::PasteImage(std::sync::Arc::new(egui::ColorImage::new([1, 1], vec![egui::Color32::WHITE]))));
    h.run();
    assert_eq!(h.state().doc.vectors.len(), 4);
}

/// With an address for reports, the feedback form's button opens a message to it in the mail
/// program, with the title and the text the form shows; a text too long for a mail link is
/// copied and the message asks for it to be pasted.
#[test]
fn feedback_goes_by_mail_when_the_release_has_an_address() {
    let (link, long) = crate::ui::feedback::mail_link("reports@example.org", "Burin: [Problem] Cut stops", "It stopped at 50%.");
    assert!(!long);
    assert!(link.starts_with("mailto:reports@example.org?subject=Burin%3A%20%5BProblem%5D%20Cut%20stops&body=It%20stopped"), "{link}");
    let (_, long) = crate::ui::feedback::mail_link("reports@example.org", "t", &"x".repeat(3000));
    assert!(long, "too long for a mail link");
    let mut h = harness();
    h.state_mut().report.address = Some("reports@example.org".into());
    h.state_mut().report.issues_page = Some("https://example.org/issues/new".into());
    let ctx = h.ctx.clone();
    h.state_mut().open_feedback(&ctx, None);
    h.run();
    h.get_all_by_value("").next().unwrap().focus();
    h.run();
    h.get_all_by_value("").next().unwrap().type_text("Cut stops");
    h.run();
    h.get_by_label("Send by Mail").click();
    h.run();
    let sent = h.state().report.last_draft.clone().unwrap();
    assert!(sent.starts_with("mailto:reports@example.org?subject=Burin%3A%20%5BProblem%5D%20Cut%20stops"), "{sent}");
    assert!(h.query_by_label("Open a Draft in the Browser").is_none(), "by mail only");
}

/// Send posts the report the form shows to the relay, and says when it has gone; a refusal for
/// too many reports is said in plain words.
#[test]
fn feedback_is_sent_straight_to_the_relay() {
    use std::io::{Read, Write};
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/api/report", server.local_addr().unwrap());
    let heard = std::thread::spawn(move || {
        let (mut conn, _) = server.accept().unwrap();
        conn.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
        let mut got = Vec::new();
        let mut buf = [0u8; 4096];
        // Headers, then as much body as they announce.
        loop {
            let n = conn.read(&mut buf).unwrap_or(0);
            got.extend_from_slice(&buf[..n]);
            let text = String::from_utf8_lossy(&got).to_string();
            if let Some(end) = text.find("\r\n\r\n") {
                let length = text
                    .lines()
                    .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0)))
                    .unwrap_or(0);
                if got.len() >= end + 4 + length || n == 0 {
                    break;
                }
            }
            if n == 0 {
                break;
            }
        }
        conn.write_all(
            b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 11\r\nConnection: close\r\n\r\n{\"ok\":true}",
        )
        .unwrap();
        String::from_utf8_lossy(&got).to_string()
    });
    let mut h = harness();
    h.state_mut().report.relay = Some(url);
    h.state_mut().report.address = Some("reports@example.org".into());
    let ctx = h.ctx.clone();
    h.state_mut().open_feedback(&ctx, None);
    h.run();
    h.get_all_by_value("").next().unwrap().focus();
    h.run();
    h.get_all_by_value("").next().unwrap().type_text("Cut stops");
    h.run();
    h.get_by_label("Send").click();
    h.step();
    let request = heard.join().unwrap();
    assert!(request.starts_with("POST /api/report"), "{request}");
    let body = &request[request.find("\r\n\r\n").unwrap() + 4..];
    let sent: serde_json::Value = serde_json::from_str(body).unwrap();
    assert_eq!(sent["kind"], "Problem");
    assert_eq!(sent["title"], "Cut stops");
    assert!(sent["text"].as_str().unwrap().contains("### Details"), "the details shown go too");
    // The answer comes back on another thread.
    for _ in 0..100 {
        h.step();
        if h.state().report.form.as_ref().is_some_and(|f| f.sent) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    h.run();
    h.get_by_label("Sent. Thank you!");
    // Mail stays as another way; the browser draft isn't offered.
    h.get_by_label("Send by Mail");
    assert!(h.query_by_label("Open a Draft in the Browser").is_none());
    assert!(crate::ui::feedback::relay_answer(429, true).unwrap_err().contains("last hour"));
    assert!(crate::ui::feedback::relay_answer(0, false).unwrap_err().contains("internet"));
}

/// The person's request: the sheets beside the material's size at the top right, and each sheet's
/// machine file saved at once, each with its own origin.
#[test]
fn sheets_at_the_top_and_a_file_for_each() {
    use crate::cam::toolpath::Move;
    let mut h = job_with_square([5.0, 5.0]);
    let tp = |sheet: u8, name: &str| {
        let mut op = crate::cam::toolpath::blank_op(
            crate::cam::toolpath::OpKind::Profile,
            name.into(),
            crate::cam::toolpath::default_tools()[0].clone(),
            0.5,
            Vec::new(),
        );
        op.merged = true;
        let moves = std::sync::Arc::new(vec![
            Move { p: [0.0, 0.0, 0.8], rapid: true, join: false },
            Move { p: [2.0, 2.0, 0.2], rapid: true, join: false },
            Move { p: [2.0, 2.0, -0.1], rapid: false, join: false },
            Move { p: [3.0, 2.0, -0.1], rapid: false, join: false },
            Move { p: [3.0, 2.0, 0.8], rapid: true, join: false },
        ]);
        crate::ui::app::Toolpath {
            group: None,
            op,
            visible: true,
            color: [0, 0, 0],
            moves: moves.clone(),
            kept_moves: Some(moves),
            kept_steps: None,
            face: 0,
            sheet,
        }
    };
    h.state_mut().doc.toolpaths.push(tp(0, "First"));
    h.state_mut().add_sheet();
    // The second sheet's zero is in its middle.
    h.state_mut().doc.job.datum = crate::ui::app::Datum::Centre;
    h.state_mut().doc.toolpaths.push(tp(1, "Second"));
    h.state_mut().rename_sheet(1, "Walnut");
    h.run();
    // The chip says which sheet is shown; its list shows another.
    click(&mut h, "Sheets");
    // The list shows each sheet with its size.
    h.get_by_label_contains("Walnut   ");
    h.get_by_label_contains("Sheet 1   ").click();
    h.run();
    assert_eq!(h.state().doc.active_sheet, 0);
    // One file for each sheet, each from its own toolpaths and measured from its own zero.
    let mut problems = Vec::new();
    let files = h.state_mut().sheet_files("job", &mut problems);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(files.iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), ["Sheet 1", "Walnut"]);
    let (w, ht) = (h.state().doc.sheet_job(1).width, h.state().doc.sheet_job(1).height);
    let x_of = |text: &str| -> f64 {
        let line =
            text.lines().find(|l| l.contains("X3") || l.contains(&format!("X{}", crate::cam::toolpath::trim(3.0 - w / 2.0)))).unwrap_or("");
        line.split_whitespace().find_map(|t| t.strip_prefix('X')).and_then(|v| v.parse().ok()).unwrap_or(f64::NAN)
    };
    assert!((x_of(&files[0].1) - 3.0).abs() < 1e-3, "{}", files[0].1);
    assert!((x_of(&files[1].1) - (3.0 - w / 2.0)).abs() < 1e-3, "{}", files[1].1);
    let _ = ht;
    // Working them out leaves the sheet shown as it was.
    assert_eq!(h.state().doc.active_sheet, 0);
    assert_eq!(h.state().doc.job.datum, h.state().doc.sheet_job(0).datum);
}

/// The person's request: copies of an object made with variables, a variable stepped at each
/// copy, texts filled from the lines of a CSV with column names.
#[test]
fn copies_with_variables_step_and_fill_from_data() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().set_variables(vec![crate::formula::Variable { name: "a".into(), value: 10.0 }]).unwrap();
    // A rectangle {a} wide, and a text holding ##nom## (a column) and {a} (a variable).
    let mut f = crate::ui::app::DrawForm::new(crate::ui::app::DrawKind::Rect, &h.state().doc.job);
    (f.w, f.h, f.c) = (10.0, 5.0, [20.0, 20.0]);
    f.formulas.insert("w".into(), "{a}".into());
    h.state_mut().left = LeftForm::Draw(f);
    h.state_mut().apply_draw();
    let rect = h.state().doc.vectors[0].id;
    let label = Prim::Text { at: [15.0, 10.0], height: 3.0, text: "##nom## {a}".into(), style: Default::default() };
    let text = h.state_mut().doc.add_vector(label.paths(), label);
    h.state_mut().left = LeftForm::None;
    h.state_mut().selected = vec![rect, text];
    h.state_mut().open_var_copy();
    {
        let f = h.state_mut().var_copy.as_mut().unwrap();
        f.steps = vec![("a".into(), 10.0)];
        f.data = "nom;prenom\nMartin;Anne\nDurand;Paul\n".into();
        f.titles = true;
        // Three columns, 40 from one to the next.
        (f.cols, f.dx, f.dy, f.use_offset) = (3, 40.0, 30.0, true);
    }
    h.run();
    assert!(h.get_all_by_label("Copy with Variables").count() >= 1);
    click(&mut h, "Make the copies");
    let doc = &h.state().doc;
    // Two lines of data: two copies, each a rectangle and a text.
    assert_eq!(doc.vectors.len(), 6);
    let texts: Vec<String> =
        doc.vectors.iter().filter_map(|v| if let Prim::Text { text, .. } = &v.prim { Some(text.clone()) } else { None }).collect();
    assert_eq!(texts, ["##nom## {a}", "Martin 20", "Durand 30"]);
    // The copies' rectangles are a = 20 and 30 wide, placed one step on each.
    let widths: Vec<f64> = doc
        .vectors
        .iter()
        .filter(|v| matches!(v.prim, Prim::Rect { .. }))
        .map(|v| {
            let (lo, hi) = crate::geom::bbox(&v.paths).unwrap();
            hi[0] - lo[0]
        })
        .collect();
    assert_eq!(widths, [10.0, 20.0, 30.0]);
    let middles: Vec<f64> = doc
        .vectors
        .iter()
        .filter(|v| matches!(v.prim, Prim::Rect { .. }))
        .map(|v| {
            let (lo, hi) = crate::geom::bbox(&v.paths).unwrap();
            (lo[0] + hi[0]) / 2.0
        })
        .collect();
    assert_eq!(middles, [20.0, 60.0, 100.0]);
    // Without column names, the columns go to the {name}s in order.
    let (names, lines) = crate::formula::read_data("Martin;Anne", false);
    assert!(names.is_empty() && lines[0][0] == "Martin");
}

/// The person asked for a tab of CNC machines in Machining: each keeps its post processor, its
/// travel, its speeds and acceleration. The one in use picks the post processor, checks the job and
/// gives the machining time.
#[test]
fn a_cnc_machine_picks_the_post_checks_the_job_and_times_it() {
    let mut h = square_with_profile();
    h.state_mut().set_persona(crate::ui::app::Persona::Machining);
    h.run();
    click(&mut h, "CNC machines");
    assert!(matches!(h.state().right, RightMode::Machines));
    h.get_by_label_contains("No machine yet");
    click(&mut h, "Add a machine");
    assert_eq!(h.state().machines.list.len(), 1);
    assert_eq!(h.state().machines.edit, Some(0));
    // Its post processor is another one than the file form's; using it chooses that one.
    let other = h.state().post_name(3);
    assert_ne!(h.state().posts.index, 3);
    h.state_mut().machines.list[0].post = other.clone();
    let plain = h.state().toolpath_seconds(&h.state().doc.toolpaths[0].clone(), crate::cam::toolpath::RAPID_RATE_MM);
    click(&mut h, "Use this machine");
    assert_eq!(h.state().machines.chosen, Some(0));
    assert_eq!(h.state().posts.index, 3);
    h.get_by_label_contains("fit this machine");
    // The toolpath's form says when its tool is past the machine, in the checks' words.
    h.state_mut().machines.list[0].max_feed = 1.0;
    h.state_mut().selected_tp = Some(0);
    h.state_mut().edit_toolpath();
    h.run();
    h.get_by_label_contains("past the machine's fastest cut");
    h.state_mut().machines.list[0].max_feed = 0.0;
    h.state_mut().right = RightMode::Machines;
    h.run();
    // The time now follows the machine: a slow one takes longer.
    let t = h.state().doc.toolpaths[0].clone();
    let fast = h.state().toolpath_seconds(&t, crate::cam::toolpath::RAPID_RATE_MM);
    assert!(fast > 0.0 && (fast - plain).abs() > 1e-6, "{fast} vs {plain}");
    h.state_mut().machines.list[0].accel = 5.0;
    let slow = h.state().toolpath_seconds(&t, crate::cam::toolpath::RAPID_RATE_MM);
    assert!(slow > fast, "{slow} > {fast}");
    // A machine too small for the material says so, here and in the checks.
    let width = h.state().doc.job.width;
    let mm = if h.state().doc.job.units == crate::ui::app::Units::Mm { 1.0 } else { 25.4 };
    h.state_mut().machines.list[0].travel[0] = width * mm / 2.0;
    h.run();
    h.get_by_label_contains("past the machine's");
    let found = crate::ui::toolpaths::checks::check_all(h.state(), None);
    assert!(found.iter().any(|f| f.text.contains("past the machine's")), "{:?}", found.iter().map(|f| &f.text).collect::<Vec<_>>());
    // The file form chooses either a post processor or a machine: here the machine, with its post.
    h.state_mut().right = RightMode::Save;
    h.run();
    h.get_by_label_contains(&format!("Written with {other}."));
    // Choosing a post processor straight away leaves the machine out.
    click(&mut h, "A post processor");
    assert_eq!(h.state().machines.chosen, None);
    assert!(h.query_by_label_contains("Written with").is_none());
    let t = h.state().doc.toolpaths[0].clone();
    assert!((h.state().toolpath_seconds(&t, crate::cam::toolpath::RAPID_RATE_MM) - plain).abs() < 1e-9, "the usual estimate again");
    // And the machine again.
    click(&mut h, "A CNC machine");
    assert_eq!(h.state().machines.chosen, Some(0));
    assert_eq!(h.state().posts.index, 3);
    // The job sheet names it and times the job with it.
    let sheet = h.state().job_sheet_html("job");
    assert!(sheet.contains("Machine 1") && sheet.contains("Estimates for Machine 1"), "the job sheet names the machine");
    // From its tab, going back to a post processor chosen straight away.
    h.state_mut().right = RightMode::Machines;
    h.run();
    click(&mut h, "Choose a post processor instead");
    assert_eq!(h.state().machines.chosen, None);
    assert!(!h.state().job_sheet_html("job").contains("Machine 1"));
    // A machine whose post processor file isn't loaded says so and keeps the one there was.
    h.state_mut().machines.list[0].post = "Not loaded (*.tap)".into();
    h.state_mut().use_machine(0);
    assert_eq!(h.state().posts.index, 3);
    assert!(h.state().status.contains("isn't loaded"), "{}", h.state().status);
    // Duplicating twice gives each copy a name of its own; a name already taken is pointed out.
    h.state_mut().machines.edit = Some(0);
    h.state_mut().right = RightMode::Machines;
    h.run();
    click(&mut h, "Duplicate");
    h.state_mut().machines.edit = Some(0);
    h.run();
    click(&mut h, "Duplicate");
    let names: Vec<String> = h.state().machines.list.iter().map(|m| m.name.clone()).collect();
    assert_eq!(names, ["Machine 1", "Machine 1 (copy)", "Machine 1 (copy) 2"]);
    h.state_mut().machines.list[2].name = "Machine 1".into();
    h.run();
    h.get_by_label_contains("a name of its own");
    h.state_mut().machines.list.truncate(1);
    h.state_mut().machines.edit = Some(0);
    // Loading post processor files leaves the machine in use writing with its own.
    h.state_mut().machines.list[0].post = other.clone();
    h.state_mut().use_machine(0);
    let dir = std::env::temp_dir().join(format!("burin-machine-pp-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let pp = dir.join("mine.pp");
    std::fs::write(&pp, "POST_NAME = \"Mine (*.tap)\"\nFILE_EXTENSION = \"tap\"\nUNITS = \"MM\"\nVAR X_POSITION = [X|C| X|1.3]\nVAR Y_POSITION = [Y|C| Y|1.3]\nVAR Z_POSITION = [Z|C| Z|1.3]\nbegin HEADER\n\"G21\"\nbegin RAPID_MOVE\n\"G0 [X] [Y] [Z]\"\nbegin FEED_MOVE\n\"G1 [X] [Y] [Z]\"\n").unwrap();
    h.state_mut().report_loaded_posts(vec![pp]);
    assert!(!h.state().posts.loaded.is_empty(), "{:?}", h.state().message);
    assert_eq!(h.state().posts.index, 3, "still the machine's own");
    // Deleting it leaves no machine in use.
    h.run();
    click(&mut h, "Delete");
    assert!(h.state().machines.list.is_empty());
    assert_eq!(h.state().machines.chosen, None);
}

/// The person asked for more post processors out of the box: the list carries those that come
/// with Burin, after its own formats; one of them can be saved as a copy to adapt, not removed.
#[test]
fn post_processors_that_come_with_burin_are_in_the_list() {
    let mut h = square_with_profile();
    let names: Vec<String> = h.state().post_order().into_iter().map(|i| h.state().post_name(i)).collect();
    for expected in ["LinuxCNC (*.ngc)", "Mach4 (*.tap)", "UCCNC (*.nc)", "FluidNC (*.nc)", "Masso G3 (*.nc)", "ShopBot (mm) (*.sbp)"] {
        assert!(names.iter().any(|n| n == expected), "{expected} in {names:?}");
    }
    assert_eq!(names[..crate::cam::toolpath::POSTS.len()], crate::cam::toolpath::POSTS.map(|p| p.0.to_string()), "Burin's own first");
    let linuxcnc = (0..h.state().post_count()).find(|i| h.state().post_name(*i) == "LinuxCNC (*.ngc)").unwrap();
    h.state_mut().posts.index = linuxcnc;
    h.state_mut().right = RightMode::Save;
    h.run();
    h.get_by_label_contains("Comes with Burin");
    h.get_by_label("Save a copy to adapt...");
    assert!(h.query_by_label("Remove this post processor").is_none(), "it can't be taken out of the list");
    h.get_by_label("Corner tolerance for LinuxCNC (G64 P)");
    // Its file: LinuxCNC's own extension, in the job's unit.
    assert_eq!(h.state().post_extension(linuxcnc), "ngc");
    let text = h.state().gcode_text(None).unwrap();
    let code = if h.state().doc.job.units == crate::ui::app::Units::Mm { "G21" } else { "G20" };
    assert!(text.contains(code) && text.contains("M30"), "{text}");
    // A machine can take it too.
    h.state_mut().right = RightMode::Machines;
    h.run();
    click(&mut h, "Add a machine");
    h.state_mut().machines.list[0].post = "LinuxCNC (*.ngc)".into();
    h.state_mut().use_machine(0);
    assert_eq!(h.state().posts.index, linuxcnc);
}

/// Opening the sample starts afresh: a change undone in the project before can't be redone into it.
#[test]
fn opening_the_sample_leaves_nothing_to_redo_from_before() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().checkpoint();
    h.state_mut().doc.vectors.clear();
    h.state_mut().do_undo();
    assert_eq!(h.state().redo.len(), 1);
    h.state_mut().load_sample();
    assert!(h.state().redo.is_empty() && h.state().undo.is_empty());
}

/// Saving in batches, as the person asked: the visible toolpaths, a file for each run with the
/// same tool, in list order, none with a tool change in it.
#[test]
fn one_machine_file_for_each_tool() {
    let mut h = square_with_profile();
    let first = h.state().doc.toolpaths[0].clone();
    let mut same = first.clone();
    same.op.name = "Profile same tool".into();
    let mut other = first.clone();
    other.op.name = "Profile other tool".into();
    other.op.tool.dia *= 2.0;
    other.op.tool.name = "Bigger".into();
    h.state_mut().doc.toolpaths.extend([same, other]);
    assert_eq!(h.state().tool_files(), vec![vec![0, 1], vec![2]]);
    h.state_mut().right = RightMode::Save;
    h.run();
    h.get_by_label("One file for each tool...");
    let dir = std::env::temp_dir().join(format!("burin-tool-files-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (written, problems) = h.state_mut().write_tool_files(&dir, "job", "nc");
    assert_eq!((written, problems.len()), (2, 0));
    let mut names: Vec<String> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
    names.sort();
    assert_eq!(names, ["job - 1 Profile 1.nc", "job - 2 Profile other tool.nc"]);
    let one = std::fs::read_to_string(dir.join(&names[0])).unwrap();
    let two = std::fs::read_to_string(dir.join(&names[1])).unwrap();
    assert!(one.contains("Profile same tool") && !one.contains("Profile other tool"), "{one}");
    assert!(two.contains("Profile other tool") && !two.contains("Profile same tool"));
    // Every toolpath shows again as it was.
    assert!(h.state().doc.toolpaths.iter().all(|t| t.visible));
}

/// A toolpath template on a job of several sheets: asked first, then on every sheet, each with
/// that sheet's shapes and named after it, undone in one step.
#[test]
fn a_template_goes_on_every_sheet() {
    let mut h = square_with_profile();
    let template = serde_json::to_string(&h.state().template_of(false).unwrap()).unwrap();
    h.state_mut().doc.toolpaths.clear();
    h.state_mut().add_sheet();
    h.state_mut().show_sheet(0);
    let steps = h.state().undo.len();
    h.state_mut().load_template(&template).unwrap();
    assert!(h.state().tp_tools.template_sheets.is_some(), "asked first");
    h.run();
    click(&mut h, "Every sheet");
    let t = &h.state().doc.toolpaths;
    assert_eq!(t.len(), 2);
    assert_eq!((t[0].sheet, t[1].sheet), (0, 1));
    assert!(
        t[0].op.name.starts_with(&h.state().doc.sheet_name(0)) && t[1].op.name.starts_with(&h.state().doc.sheet_name(1)),
        "{} / {}",
        t[0].op.name,
        t[1].op.name
    );
    assert_eq!(h.state().doc.active_sheet, 0, "back on the sheet shown");
    assert_eq!(h.state().undo.len(), steps + 1, "one step of undo");
    h.state_mut().do_undo();
    assert!(h.state().doc.toolpaths.is_empty());
}

/// The post processors chosen last come first in the list, the newest at the top, five at most.
#[test]
fn recent_post_processors_come_first() {
    let mut h = square_with_profile();
    for k in [2, 3, 2, 4, 5, 6, 0] {
        h.state_mut().posts.index = k;
        h.state_mut().note_recent_post();
    }
    assert_eq!(h.state().recent_post_places(), vec![0, 6, 5, 4, 2], "newest first, no twice, five at most");
    h.state_mut().right = RightMode::Save;
    h.run();
}

/// Web addresses in a tool's notes become links.
#[test]
fn web_addresses_in_tool_notes_are_found() {
    let found = crate::ui::panels::web_links(
        "Bought at https://example.com/bits/6mm. Data: http://example.org/sheet.pdf, and nothing else www.no.com",
    );
    assert_eq!(found, ["https://example.com/bits/6mm", "http://example.org/sheet.pdf"]);
}

/// The job's material picks a tool's own rates for it when the tool is chosen for a toolpath.
#[test]
fn a_tool_chosen_for_a_toolpath_takes_its_rates_for_the_job_material() {
    let mut h = square_with_profile();
    let mut tool = h.state().doc.tools[0].clone();
    tool.feed = 77.0;
    crate::cam::rates::keep_for(&mut tool, crate::cam::rates::Material::Mdf, None);
    tool.feed = 11.0;
    h.state_mut().doc.cut_material = Some("mdf".into());
    h.state_mut().edit_toolpath();
    h.state_mut().tool_list.picked = Some((0, tool));
    h.run();
    let crate::ui::app::RightMode::Op { op, .. } = &h.state().right else { panic!("the form") };
    let k = if op.tool.metric == h.state().doc.tools[0].metric {
        1.0
    } else if op.tool.metric {
        25.4
    } else {
        1.0 / 25.4
    };
    assert!((op.tool.feed - 77.0 * k).abs() < 1e-9, "{}", op.tool.feed);
}

/// With a CNC machine in use, a tool's rates kept for that machine win over those for any machine;
/// the tool list offers to keep them for it alone.
#[test]
fn a_tool_takes_the_rates_kept_for_the_machine_in_use() {
    let mut h = square_with_profile();
    let mut tool = h.state().doc.tools[0].clone();
    tool.feed = 77.0;
    crate::cam::rates::keep_for(&mut tool, crate::cam::rates::Material::Mdf, None);
    tool.feed = 99.0;
    crate::cam::rates::keep_for(&mut tool, crate::cam::rates::Material::Mdf, Some("Big router"));
    tool.feed = 11.0;
    h.state_mut().machines.list.push(crate::ui::toolpaths::machines::MachineProfile::new("Big router", "G-Code (inch) (*.tap)"));
    h.state_mut().machines.chosen = Some(0);
    h.state_mut().doc.cut_material = Some("mdf".into());
    h.state_mut().edit_toolpath();
    h.state_mut().tool_list.picked = Some((0, tool));
    h.run();
    let crate::ui::app::RightMode::Op { op, .. } = &h.state().right else { panic!("the form") };
    let k = if op.tool.metric == h.state().doc.tools[0].metric {
        1.0
    } else if op.tool.metric {
        25.4
    } else {
        1.0 / 25.4
    };
    assert!((op.tool.feed - 99.0 * k).abs() < 1e-9, "{}", op.tool.feed);
    // The tool list has the choice.
    h.state_mut().right = RightMode::List;
    h.state_mut().open_tool_list(None);
    h.run();
    h.get_by_label("Only on Big router");
}

/// The tool list can show only the tools set for the job's material.
#[test]
fn the_tool_list_keeps_to_the_tools_set_for_the_material() {
    let mut h = square_with_profile();
    h.state_mut().doc.cut_material = Some("mdf".into());
    let names: Vec<String> = h.state().doc.tools.iter().map(|t| t.name.clone()).collect();
    crate::cam::rates::keep_for(&mut h.state_mut().doc.tools[1], crate::cam::rates::Material::Mdf, None);
    h.state_mut().open_tool_list(None);
    h.run();
    assert!(h.query_by_label(&names[2]).is_some(), "every tool at first");
    h.state_mut().tool_list.for_material = true;
    h.run();
    h.run();
    assert!(h.query_by_label(&names[1]).is_some(), "the one set for MDF");
    assert!(h.query_by_label(&names[2]).is_none(), "the others not");
}

/// With no job open, the tool database and the post processors can be reached from the start screen.
#[test]
fn the_tool_database_opens_with_no_job() {
    let mut h = harness();
    assert!(h.state().screen == crate::ui::app::Screen::Start);
    h.get_all_by_role_and_label(egui::accesskit::Role::Button, "Toolpaths").next().unwrap().click();
    h.run();
    h.get_by_label("Install Post Processor...");
    click(&mut h, "Tool Database...");
    assert!(h.state().tool_list.open, "the tool list is open");
}

/// The first machine file on a computer waits for a post processor to be chosen: none is picked
/// by default, and once one is, the choice holds.
#[test]
fn the_first_machine_file_waits_for_a_chosen_format() {
    use egui_kittest::kittest::NodeT;
    let mut h = square_with_profile();
    h.state_mut().posts.never_chosen = true;
    h.state_mut().right = RightMode::Save;
    h.state_mut().right_open = true;
    h.run();
    h.get_by_value("Choose your machine's format");
    assert!(h.get_by_label("Save the file...").accesskit_node().is_disabled(), "nothing written for a machine nobody chose");
    // Asked for from elsewhere, the form comes up instead.
    h.state_mut().save_gcode_dialog();
    assert!(h.state().message.as_ref().is_some_and(|m| m.contains("format first")));
    h.state_mut().message = None;
    h.run();
    // Choosing one, even the first of the list, counts.
    h.get_by_value("Choose your machine's format").click();
    h.run();
    let first = h.state().post_name(h.state().post_order()[0]);
    h.get_by_label(first.as_str()).click();
    h.run();
    assert!(!h.state().posts.never_chosen);
    assert!(!h.get_by_label("Save the file...").accesskit_node().is_disabled());
}

/// The program's own readers, given damaged files (the others are in tests/damaged.rs).
#[test]
fn damaged_reliefs_clipart_and_variables_are_turned_down() {
    use super::damage::{as_text, survives};
    let app = std::cell::RefCell::new(App::default());
    let mut solid = vec![0u8; 80];
    solid.extend(2u32.to_le_bytes());
    for z in [0.0f32, 3.0] {
        solid.extend([0u8; 12]);
        for v in [0.0, 0.0, z, 10.0, 0.0, z, 0.0, 10.0, 1.0f32] {
            solid.extend(v.to_le_bytes());
        }
        solid.extend([0u8; 2]);
    }
    let words = b"solid a\nfacet normal 0 0 1\nouter loop\nvertex 0 0 1\nvertex 10 0 2\nvertex 0 10 3\nendloop\nendfacet\nendsolid a\n";
    for (name, file, text) in [("STL", &solid[..], false), ("STL in words", &words[..], true)] {
        app.borrow_mut().open_model_bytes("a.stl".into(), file).unwrap();
        survives(name, file, text, |b| {
            let _ = app.borrow_mut().open_model_bytes("a.stl".into(), b);
        });
    }
    let shape = crate::model3d::relief::Component {
        name: "Dome".into(),
        paths: vec![crate::geom::Path::closed(crate::geom::circle([5.0, 5.0], 2.0))],
        profile: crate::model3d::relief::Profile::Round,
        height: 2.0,
        base: 0.0,
        combine: crate::model3d::relief::Combine::Add,
        visible: true,
        surface: None,
        whole: false,
        ..Default::default()
    };
    let clip = crate::ui::model::modeltools::clip3d_text(&[shape]);
    assert!(crate::ui::model::modeltools::read_clip3d(&clip).is_ok());
    survives("3D clipart", clip.as_bytes(), true, |b| {
        let _ = crate::ui::model::modeltools::read_clip3d(&as_text(b));
    });
    survives("variables", b"[DocumentVariables]\nVersion=1\n[Variables]\nWidth=12.5\nHeight=3\n", true, |b| {
        let _ = crate::ui::variables::read_docvars(&as_text(b), &mut Vec::new());
    });
}

/// A project damaged one way or another opens, or says why not; and what opens can be drawn.
#[test]
fn damaged_projects_open_or_say_why_not() {
    use super::damage::survives_some;
    let dir = std::env::temp_dir().join(format!("burin-damaged-projects-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let whole = include_bytes!("../../../testdata/project-0.15.1.burin");
    let h = std::cell::RefCell::new(harness());
    survives_some(20, "project", whole, true, |b| {
        let file = dir.join("damaged.burin");
        std::fs::write(&file, b).unwrap();
        let mut h = h.borrow_mut();
        if h.state_mut().open_path(file).is_ok() {
            h.state_mut().view2d.auto_fit = true;
            h.step();
        }
    });
    std::fs::remove_dir_all(&dir).unwrap();
}
