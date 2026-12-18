//! Toolpaths made from shapes and models, their clearing tools and their machine files.

use super::*;

#[test]
fn profile_flow_ends_in_preview_with_a_cut_through_ring() {
    let mut a = working();
    a.machining.auto_open_3d = true;
    add_circle(&mut a, [4.3, 6.0], 1.2);
    a.start_op(OpKind::Profile);
    a.calculate_op();
    assert!(matches!(a.machining.right, RightMode::Preview));
    assert!(a.layout.view3d);
    a.preview(vec![0]);
    a.finish_preview();
    let sim = a.model3d.view.carve.sim.as_ref().unwrap();
    assert!(sim.grid.sample(4.3 + 1.325, 6.0) <= -0.49, "the ring goes through");
    assert_eq!(sim.grid.sample(4.3, 6.0), 0.0, "the disc is untouched");
    assert_eq!(sim.grid.sample(1.0, 1.0), 0.0, "the sheet is untouched");
    a.model3d.view.undo_preview();
    assert!(a.model3d.view.carve.sim.is_none());
}

#[test]
fn calculating_stays_in_the_view_in_use_unless_asked_to_open_the_3d_view() {
    for in_3d in [false, true] {
        let mut a = working();
        assert!(!a.machining.auto_open_3d, "off unless the person ticks it");
        add_circle(&mut a, [4.3, 6.0], 1.2);
        a.layout.view3d = in_3d;
        a.start_op(OpKind::Profile);
        a.calculate_op();
        assert_eq!(a.work.doc.toolpaths.len(), 1);
        assert_eq!(a.layout.view3d, in_3d, "the view in use stays");
        assert!(matches!(a.machining.right, RightMode::List), "back to the list, no simulation");
        assert_eq!(a.work.selection.toolpath, Some(0), "the new toolpath is the one chosen");
    }
}

#[test]
fn calculate_without_a_selection_explains_itself() {
    let mut a = working();
    a.start_op(OpKind::Profile);
    a.calculate_op();
    match &a.machining.right {
        RightMode::Op { error: Some(e), .. } => assert!(e.contains("Select")),
        other => panic!("expected an explanation, got {other:?}"),
    }
    assert!(a.work.doc.toolpaths.is_empty());
}

#[test]
fn model_shapes_feed_3d_cuts() {
    let mut a = working();
    add_circle(&mut a, [5.0, 5.0], 3.0);
    let form =
        ShapeForm { profile: Profile::Round, height: 0.4, base: 0.0, combine: Combine::Add, shaping: Default::default(), editing: None };
    a.add_component(form);
    a.refresh_model();
    assert!((a.work.model.as_ref().unwrap().max() - 0.4).abs() < 0.01);
    a.start_op(OpKind::Finish3D);
    if let RightMode::Op { op, .. } = &mut a.machining.right {
        op.boundary = toolpath::Boundary::Material;
        op.raster = true;
    }
    a.calculate_op();
    assert_eq!(a.work.doc.toolpaths.len(), 1);
    a.preview(vec![0]);
    a.finish_preview();
    let sim = a.model3d.view.carve.sim.as_ref().unwrap();
    assert!(sim.grid.sample(5.0, 5.0) > -0.03, "peak is near the top");
    assert!(sim.grid.sample(0.5, 0.5) < -0.35, "around the shape is cut down");
}

#[test]
fn a_clearance_tool_makes_a_second_path_for_the_wall() {
    let mut a = working();
    a.work.doc.add_vector(vec![Path::closed(geom::rect([5.0, 5.0], 4.0, 4.0, 0.0))], Prim::Free);
    a.work.select_all();
    a.start_op(OpKind::Pocket);
    let big = a.work.doc.tools.iter().find(|t| t.label() == "End Mill (0.5 inch)").unwrap().clone();
    if let RightMode::Op { op, .. } = &mut a.machining.right {
        op.clearance_tool = Some(big);
    }
    a.calculate_op();
    assert_eq!(a.work.doc.toolpaths.len(), 2);
    assert!(a.work.doc.toolpaths[0].op.name.starts_with("Pocket 1 [Clear: "), "{}", a.work.doc.toolpaths[0].op.name);
    assert_eq!(a.work.doc.toolpaths[1].op.name, "Pocket 1");
    assert!(a.work.doc.toolpaths[1].op.rest_only);
}

/// Three clearing tools: a toolpath for each, the smaller ones cutting only what was left;
/// changing the pocket again replaces them rather than adding more.
#[test]
fn clearing_tools_make_a_toolpath_each_and_editing_replaces_them() {
    let mut a = working();
    a.work.doc.add_vector(vec![Path::closed(geom::rect([5.0, 5.0], 4.0, 4.0, 0.0))], Prim::Free);
    a.work.select_all();
    a.start_op(OpKind::Pocket);
    let tool = |a: &App, label: &str| a.work.doc.tools.iter().find(|t| t.label() == label).unwrap().clone();
    let (big, mid) = (tool(&a, "End Mill (0.5 inch)"), tool(&a, "End Mill (0.25 inch)"));
    if let RightMode::Op { op, .. } = &mut a.machining.right {
        op.clearance_tool = Some(big.clone());
        op.more_clearance = vec![mid.clone()];
        assert!(op.tool.dia < mid.dia, "the toolpath's own tool is the smallest");
    }
    a.calculate_op();
    let names: Vec<&str> = a.work.doc.toolpaths.iter().map(|t| t.op.name.as_str()).collect();
    assert_eq!(names.len(), 3, "{names:?}");
    assert!(names[0].starts_with("Pocket 1 [Clear 1: ") && names[1].starts_with("Pocket 1 [Clear 2: "), "{names:?}");
    assert_eq!(names[2], "Pocket 1");
    let t = &a.work.doc.toolpaths;
    assert!(!t[0].op.rest_only && t[1].op.rest_only && t[2].op.rest_only);
    assert_eq!(t[1].op.clearance_tool.as_ref().map(|c| c.dia), Some(big.dia), "the middle one follows the big one");
    assert_eq!(t[2].op.last_clearance().map(|c| c.dia), Some(mid.dia), "the toolpath's own tool follows the middle one");
    // Edited again: still three.
    a.work.selection.toolpath = Some(2);
    a.edit_toolpath();
    a.calculate_op();
    assert_eq!(a.work.doc.toolpaths.len(), 3, "{:?}", a.work.doc.toolpaths.iter().map(|t| t.op.name.as_str()).collect::<Vec<_>>());
}

/// A V-Carve's clearing toolpath that would cut nothing is left out, with a message that
/// says why: a narrow strip has no flat wide enough for a big clearing tool.
#[test]
fn an_empty_flat_clearing_is_dropped_with_a_reason() {
    for (width, flat, says) in [(0.2, 0.05, "wide enough"), (0.2, 0.4, "never gets down")] {
        let mut a = working();
        a.work.doc.add_vector(vec![Path::closed(geom::rect([5.0, 5.0], width, 4.0, 0.0))], Prim::Free);
        a.work.select_all();
        a.start_op(OpKind::VCarve);
        let big = a.work.doc.tools.iter().find(|t| t.label() == "End Mill (0.5 inch)").unwrap().clone();
        let vbit = a.work.doc.tools.iter().find(|t| t.label() == "V-Bit (90° 1.25 inch)").unwrap().clone();
        if let RightMode::Op { op, .. } = &mut a.machining.right {
            op.tool = vbit;
            op.flat_depth = flat;
            op.clearance_tool = Some(big);
        }
        a.calculate_op();
        assert_eq!(a.work.doc.toolpaths.len(), 1, "only the carving is kept ({says})");
        assert_eq!(a.work.doc.toolpaths[0].op.kind, OpKind::VCarve);
        let note = a.work.notices.message.clone().unwrap_or_default();
        assert!(note.contains(says), "{note}");
    }
}

#[test]
fn output_scales_when_the_machine_file_uses_another_unit() {
    let mut a = working();
    add_circle(&mut a, [5.0, 5.0], 1.0);
    a.start_op(OpKind::Drill);
    a.calculate_op();
    a.machining.machine_files.posts.index = 1;
    let text = a.gcode_text(None).unwrap();
    assert!(text.contains("G21"), "{text}");
    assert!(text.contains("X127.0000 Y127.0000 Z-12.7000"), "{text}");
}

#[test]
fn a_loaded_post_processor_writes_the_machine_file() {
    let dir = std::env::temp_dir().join(format!("burin-posts-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let good = dir.join("router.pp");
    crate::platform::write(&good, "POST_NAME = \"Router (mm) (*.tap)\"\nFILE_EXTENSION = \"tap\"\nUNITS = \"MM\"\nVAR X_POSITION = [X|C|X|1.1]\nVAR Y_POSITION = [Y|C|Y|1.1]\nVAR Z_POSITION = [Z|C|Z|1.1]\nbegin HEADER\n\"(file [TP_FILENAME])\"\nbegin RAPID_MOVE\n\"G0 [X][Y][Z]\"\nbegin FEED_MOVE\n\"G1 [X][Y][Z]\"\nbegin FOOTER\n\"END\"\n").unwrap();
    crate::platform::write(dir.join("notes.pp"), "this is not a post processor").unwrap();
    crate::platform::write(dir.join("readme.txt"), "ignored").unwrap();
    let mut a = working();
    add_circle(&mut a, [5.0, 5.0], 1.0);
    a.start_op(OpKind::Drill);
    a.calculate_op();
    let files = PostsState::files_in(&dir);
    assert_eq!(files.len(), 2, "only .pp files: {files:?}");
    let (added, failed) = a.machining.machine_files.posts.load(files.clone());
    assert_eq!(added, 1);
    assert_eq!(failed.len(), 1);
    assert!(failed[0].contains("notes.pp") && failed[0].contains("POST_NAME"), "{failed:?}");
    assert_eq!(a.machining.machine_files.posts.load(vec![good]).0, 0, "the same file isn't added twice");
    a.machining.machine_files.posts.index = toolpath::POSTS.len();
    assert_eq!(a.machining.machine_files.posts.name(a.machining.machine_files.posts.index), "Router (mm) (*.tap)");
    assert_eq!(a.machining.machine_files.posts.extension(a.machining.machine_files.posts.index), "tap");
    let text = a.gcode_text_named(None, "plate").unwrap();
    assert!(text.starts_with("(file plate)\n"), "{text}");
    assert!(
        text.contains("G0 X127.0Y127.0Z15.2\nG1 Z-12.7\n"),
        "the job's inches become the file's mm, and only what changed is written: {text}"
    );
    assert!(text.trim_end().ends_with("END"));
    a.machining.machine_files.posts.remove_selected();
    assert!(a.machining.machine_files.posts.loaded.is_empty());
    assert_eq!(a.machining.machine_files.posts.index, 0, "falls back to a built-in format");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A profile on a circle in the 10 inch material and one past its right edge cuts only the first,
/// says so at once and in the checks, and cuts the second again once the material is wide enough.
#[test]
fn a_shape_outside_the_material_waits_until_the_material_grows() {
    let mut a = working();
    let inside = add_circle(&mut a, [3.0, 5.0], 1.0);
    let outside = add_circle(&mut a, [13.0, 5.0], 1.0);
    a.work.selection.shapes = vec![inside, outside];
    a.start_op(OpKind::Profile);
    a.calculate_op();
    assert_eq!(a.work.doc.toolpaths.len(), 1);
    let near = |a: &App, x: f64| a.work.doc.toolpaths[0].moves().iter().any(|m| !m.rapid && (m.p[0] - x).hypot(m.p[1] - 5.0) < 1.5);
    assert!(near(&a, 3.0) && !near(&a, 13.0), "only the shape in the material is cut");
    assert!(a.work.notices.status.starts_with("1 shape outside the material is left out."), "{}", a.work.notices.status);
    let said: Vec<String> = crate::ui::toolpaths::checks::check_all(&a, Some(0)).into_iter().map(|f| f.text).collect();
    assert!(said.iter().any(|t| t == "1 shape outside the material is left out."), "{said:?}");
    assert!(!said.iter().any(|t| t.contains("cutting move")), "not said twice: {said:?}");
    assert_eq!(a.work.doc.toolpaths[0].op.paths.len(), 2, "the shape stays on the toolpath");
    a.work.doc.job.set_width(20.0);
    a.recalculate_all();
    assert!(near(&a, 3.0) && near(&a, 13.0), "the shape is cut again");
    let said = crate::ui::toolpaths::checks::check_all(&a, Some(0));
    assert!(!said.iter().any(|f| f.text.contains("outside the material")), "{said:?}");
}

/// With every shape outside the material, the form says why and no toolpath is made.
#[test]
fn a_toolpath_with_every_shape_outside_the_material_is_not_made() {
    let mut a = working();
    add_circle(&mut a, [5.0, 12.0], 1.0);
    a.start_op(OpKind::Pocket);
    a.calculate_op();
    match &a.machining.right {
        RightMode::Op { error: Some(e), .. } => assert!(e.contains("outside the material"), "{e}"),
        other => panic!("expected an explanation, got {other:?}"),
    }
    assert!(a.work.doc.toolpaths.is_empty());
}

/// When the material shrinks so that all of a toolpath's shapes are outside it, Recalculate leaves
/// it with no moves (those it had would cut outside) and says why; the machine file has nothing of
/// it. Once the material is big enough again, it cuts again.
#[test]
fn a_toolpath_whose_shapes_all_leave_the_material_cuts_nothing_until_they_are_back() {
    let mut a = working();
    add_circle(&mut a, [3.0, 5.0], 0.2);
    a.start_op(OpKind::Drill);
    a.calculate_op();
    add_circle(&mut a, [8.0, 5.0], 1.0);
    a.start_op(OpKind::Profile);
    a.calculate_op();
    assert!(!a.work.doc.toolpaths[1].moves().is_empty());
    a.work.doc.job.set_width(6.0);
    a.recalculate_all();
    let name = a.work.doc.toolpaths[1].op.name.clone();
    assert!(a.work.doc.toolpaths[1].moves().is_empty(), "the old moves cut outside the material");
    assert_eq!(a.work.doc.toolpaths[1].op.paths.len(), 1, "the shape stays on the toolpath");
    assert!(a.work.notices.status.contains(&format!("{name}: All its shapes are outside the material")), "{}", a.work.notices.status);
    assert!(a.work.notices.message.is_none(), "not a failure: {:?}", a.work.notices.message);
    let said = crate::ui::toolpaths::checks::check_all(&a, None);
    assert!(said.iter().any(|f| f.toolpath == name && f.text.starts_with("All its shapes are outside the material")), "{said:?}");
    assert_eq!(a.output_problem(None), None, "the other toolpaths can still be saved");
    assert_eq!(a.gcode_text(None), a.gcode_text(Some(0)), "nothing of it in the machine file");
    a.work.doc.job.set_width(10.0);
    a.recalculate_all();
    assert!(a.work.doc.toolpaths[1].moves().iter().any(|m| !m.rapid && (m.p[0] - 8.0).hypot(m.p[1] - 5.0) < 1.5), "cut again");
}

/// Each sheet's toolpaths are judged by that sheet's material, not the one showing: a shape that
/// fits the wider second sheet stays cut while the narrower first one shows.
#[test]
fn each_sheet_s_toolpaths_are_judged_by_its_own_material() {
    let mut a = working();
    a.add_sheet();
    a.work.doc.job.set_width(20.0);
    add_circle(&mut a, [13.0, 5.0], 1.0);
    a.start_op(OpKind::Profile);
    a.calculate_op();
    let cuts_it = |a: &App| a.work.doc.toolpaths[0].moves().iter().any(|m| !m.rapid && (m.p[0] - 13.0).hypot(m.p[1] - 5.0) < 1.5);
    assert!(cuts_it(&a));
    a.show_sheet(0);
    assert_eq!(a.work.doc.job.width(), 10.0);
    a.recalculate_all();
    assert!(cuts_it(&a), "kept: the second sheet is 20 wide");
    let said = crate::ui::toolpaths::checks::check_all(&a, Some(0));
    assert!(!said.iter().any(|f| f.text.contains("outside the material")), "{said:?}");
    a.show_sheet(1);
    a.recalculate_all();
    assert!(cuts_it(&a));
}

/// A shape of several outlines, as a text is, counts once when it is left out.
#[test]
fn a_shape_of_several_outlines_left_out_counts_once() {
    let mut a = working();
    let inside = add_circle(&mut a, [3.0, 5.0], 1.0);
    let square = |x: f64| Path::closed(geom::rect([x, 5.0], 1.0, 1.0, 0.0));
    let word = a.work.doc.add_vector(vec![square(12.0), square(14.0)], Prim::Free);
    a.work.selection.shapes = vec![inside, word];
    a.start_op(OpKind::Pocket);
    a.calculate_op();
    assert!(a.work.notices.status.starts_with("1 shape outside the material is left out."), "{}", a.work.notices.status);
}
