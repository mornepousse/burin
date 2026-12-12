//! Machine files: what is written, what is refused, one file for each piece, tool or sheet.

use super::*;

#[test]
fn the_save_form_offers_arcs_and_the_file_uses_them() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let id = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle([5.0, 5.0], 2.0))], Prim::Free);
    h.state_mut().work.selection.shapes = vec![id];
    h.state_mut().start_op(toolpath::OpKind::Profile);
    h.state_mut().calculate_op();
    h.state_mut().machining.right = RightMode::Save;
    h.state_mut().machining.right_open = true;
    h.run();
    assert!(!h.state().machining.machine_files.output.arcs, "off until asked for");
    let plain = h.state().gcode_text(None).unwrap();
    assert!(!plain.contains("G3") && !plain.contains("G2 "));
    click(&mut h, "Write curves as arcs (G2 / G3)");
    assert!(h.state().machining.machine_files.output.arcs);
    let text = h.state().gcode_text(None).unwrap();
    assert!(text.lines().any(|l| l.starts_with("G2 ") || l.starts_with("G3 ")), "{text}");
    assert!(text.len() < plain.len() / 2, "{} vs {}", text.len(), plain.len());
}

/// The place of PlanetCNC in the list of machine file formats, by the name kept in the settings.
fn planetcnc_place(app: &App) -> usize {
    (0..app.machining.machine_files.posts.count())
        .find(|i| app.machining.machine_files.posts.name(*i) == "PlanetCNC (mm) (*.gcode)")
        .unwrap()
}

#[test]
fn the_planetcnc_format_is_in_the_list_and_uses_arcs() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().work.doc.set_units(crate::project::Units::Mm);
    let circle = Prim::Circle { c: [100.0, 100.0], r: 40.0 };
    let id = h.state_mut().work.doc.add_vector(circle.paths(), circle);
    h.state_mut().work.selection.shapes = vec![id];
    h.state_mut().start_op(toolpath::OpKind::Profile);
    h.state_mut().calculate_op();
    h.state_mut().machining.right = RightMode::Save;
    h.state_mut().machining.right_open = true;
    let planet = planetcnc_place(h.state());
    h.state_mut().machining.machine_files.posts.index = planet;
    h.state_mut().machining.machine_files.output.arcs = true;
    h.run();
    h.get_by_label("Laid out like files this machine already runs.");
    let text = h.state().gcode_text_named(None, "sample").unwrap();
    assert!(text.starts_with("(sample)\r\n(Created: "), "{}", &text[..40]);
    assert!(text.contains("G21 G17 G40 G49 G90 G91.1 G94"));
    assert!(text.lines().any(|l| l.starts_with("G02 ") || l.starts_with("G03 ")));
    assert!(text.ends_with("G53 G00 Z#<_tc_safeheight>\r\nM2\r\n"));
    assert_eq!(h.state().machining.machine_files.posts.extension(planet), "gcode");
}

/// The same no-go zones for every machine: PlanetCNC's files too go round a clamp between two cuts.
#[test]
fn the_planetcnc_file_goes_round_no_go_zones() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().work.doc.set_units(crate::project::Units::Mm);
    let ids: Vec<u64> = [40.0, 160.0]
        .map(|x| Prim::Circle { c: [x, 100.0], r: 20.0 })
        .map(|circle| h.state_mut().work.doc.add_vector(circle.paths(), circle))
        .into();
    h.state_mut().work.selection.shapes = ids;
    h.state_mut().start_op(toolpath::OpKind::Profile);
    h.state_mut().calculate_op();
    let app = h.state_mut();
    app.machining.machine_files.posts.index = planetcnc_place(app);
    let dia = app.work.doc.toolpaths[0].op.tool.dia;
    // A clamp between the two circles, across every straight way from one to the other.
    app.work.doc.no_go = vec![crate::geom::Path::closed(crate::geom::rect([100.0, 100.0], 10.0, 80.0, 0.0))];
    let origin = app.work.doc.job.origin();
    let text = app.gcode_text(None).unwrap();
    let mut at: Option<[f64; 2]> = None;
    let mut crossed = false;
    for line in text.lines().filter(|l| l.starts_with("G0")) {
        let word = |c: char| line.split_whitespace().find_map(|w| w.strip_prefix(c).and_then(|v| v.parse::<f64>().ok()));
        let Some(from) = at.or(word('X').zip(word('Y')).map(|(x, y)| [x + origin[0], y + origin[1]])) else { continue };
        let next = [word('X').map_or(from[0], |x| x + origin[0]), word('Y').map_or(from[1], |y| y + origin[1])];
        crossed |= (from[0] < 100.0) != (next[0] < 100.0);
        for k in 0..=100 {
            let p = [0, 1].map(|a| from[a] + (next[a] - from[a]) * k as f64 / 100.0);
            let away = ((p[0] - 100.0).abs() - 5.0).max(0.0).hypot(((p[1] - 100.0).abs() - 40.0).max(0.0));
            assert!(away > dia / 2.0 - 0.01, "{line}: {p:?} is {away} from the clamp");
        }
        at = Some(next);
    }
    assert!(crossed, "it goes from one circle to the other: {text}");
}

#[test]
fn the_machine_file_uses_the_projects_own_arcs_and_positions() {
    let mut a = opened_with_toolpath("tp-file");
    a.machining.machine_files.posts.index = planetcnc_place(&a);
    a.machining.machine_files.output.arcs = true;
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
fn a_file_of_several_toolpaths_goes_home_once_and_home_follows_the_zero() {
    let mut h = job_with_square([5.0, 5.0]);
    h.get_all_by_label("Toolpaths").last().unwrap().click();
    h.run();
    let square = h.state().work.doc.vectors[0].id;
    for _ in 0..2 {
        h.state_mut().work.selection.shapes = vec![square];
        h.state_mut().start_op(toolpath::OpKind::Profile);
        h.run();
        click(&mut h, "Calculate");
        h.run();
    }
    assert_eq!(h.state().work.doc.toolpaths.len(), 2);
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
    h.state_mut().work.doc.job.set_origin([3.0, 2.0]);
    let code = h.state().gcode_text(None).unwrap();
    let points = moved(&code);
    assert_eq!(points[0], (0.0, 0.0), "{code}");
    assert_eq!(*points.last().unwrap(), (0.0, 0.0), "{code}");
    assert_eq!(times_at_home(&points, (0.0, 0.0)), 2, "{code}");
    let on_job = h.state().work.doc.machine_on_job().home();
    assert_eq!((on_job[0], on_job[1]), (3.0, 2.0));
}

#[test]
fn a_machine_file_is_refused_when_it_would_cut_the_wrong_thing() {
    let mut a = App::for_tests();
    let tools = default_tools();
    let id = a
        .work
        .doc
        .add_vector(vec![crate::geom::Path::closed(crate::geom::circle([3.0, 3.0], 1.0))], Prim::Circle { c: [3.0, 3.0], r: 1.0 });
    let paths = a.work.doc.vectors[0].paths.clone();
    let (machine, job) = (a.work.doc.machine_on_job(), JobSize::new(10.0, 10.0, 1.0));
    let add = |a: &mut App, tool: toolpath::Tool, name: &str| {
        let mut op = blank_op(OpKind::Profile, name.to_string(), tool, 0.1, paths.clone());
        op.source = vec![id];
        let moves = generate(&op, machine, &job, None).unwrap();
        a.keep_for_test(op, moves);
    };
    add(&mut a, tools[0].clone(), "First");
    assert_eq!(a.output_problem(None), None);

    // The shape moved and the toolpath didn't manage to follow.
    let keep = a.work.doc.vectors[0].paths.clone();
    a.work.doc.vectors[0].paths = vec![crate::geom::Path::closed(crate::geom::circle([6.0, 6.0], 1.0))];
    assert!(a.output_problem(None).is_some_and(|m| m.contains("First")));
    // Only the toolpath being saved counts.
    a.work.doc.toolpaths[0].visible = false;
    assert_eq!(a.output_problem(None), None);
    a.work.doc.toolpaths[0].visible = true;
    a.work.doc.vectors.clear();
    assert!(a.output_problem(None).is_some_and(|m| m.contains("First")), "its shape has gone");
    a.work.doc.add_vector(keep, Prim::Free);
    let new_id = a.work.doc.vectors[0].id;
    a.work.doc.toolpaths[0].op.source = vec![new_id];
    assert_eq!(a.output_problem(None), None);

    // Two different tools, through a post that has no way to ask for the second.
    let other = tools.iter().find(|t| t.dia != tools[0].dia).unwrap().clone();
    add(&mut a, other, "Second");
    a.work.doc.toolpaths[1].op.source = vec![new_id];
    let base = "POST_NAME = \"Plain (*.nc)\"\nFILE_EXTENSION = \"nc\"\nUNITS = \"INCHES\"\nVAR X_POSITION = [X|A|X|1.3]\nVAR Y_POSITION = [Y|A|Y|1.3]\nVAR Z_POSITION = [Z|A|Z|1.3]\nbegin RAPID_MOVE\n\"G0[X][Y][Z]\"\nbegin FEED_MOVE\n\"G1[X][Y][Z]\"\n";
    a.machining.machine_files.posts.loaded.push(PostDef::parse(base, &|_| None).unwrap());
    a.machining.machine_files.posts.index = toolpath::POSTS.len();
    assert!(a.output_problem(None).is_some_and(|m| m.contains("can't change tool")));
    assert_eq!(a.output_problem(Some(0)), None, "one at a time is fine");
    a.machining.machine_files.posts.loaded[0] = PostDef::parse(&format!("{base}begin TOOLCHANGE\n\"M6\"\n"), &|_| None).unwrap();
    assert_eq!(a.output_problem(None), None);
    // The built-in formats all stop for the tool, so they're never refused for it.
    a.machining.machine_files.posts.index = 0;
    assert_eq!(a.output_problem(None), None);
}

#[test]
fn moving_a_piece_leaves_its_toolpaths_until_recalculate_and_the_file_says_why() {
    let (mut h, outline, hole, _) = sheet_with_a_piece();
    h.state_mut().work.selection.shapes = vec![hole];
    h.state_mut().start_op(toolpath::OpKind::Drill);
    h.state_mut().calculate_op();
    h.state_mut().machining.right = RightMode::List;
    h.state_mut().layout.view3d = false;
    h.run();
    let moves = h.state().work.doc.toolpaths[0].moves.clone();
    assert_eq!(h.state().work.doc.toolpaths[0].op.source, [hole], "made from the hole alone");
    h.state_mut().work.selection.shapes = vec![outline];
    h.run();
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert!(std::sync::Arc::ptr_eq(&moves, &h.state().work.doc.toolpaths[0].moves), "not recalculated");
    assert_eq!(h.state().machining.stale.behind, [0], "the hole went with the piece");
    assert!(h.state_mut().output_problem(None).is_some_and(|m| m.contains("Recalculate")));
    click(&mut h, "Recalculate all toolpaths");
    assert!(h.state().machining.stale.behind.is_empty());
    assert_eq!(h.state_mut().output_problem(None), None);
}

#[test]
fn one_piece_is_cut_alone_and_the_project_stays_as_it_was() {
    let (mut h, outline, hole, _) = cut_piece();
    h.state_mut().work.selection.shapes = vec![outline, hole];
    h.state_mut().copy_selected();
    h.state_mut().paste();
    h.state_mut().work.translate_selected(4.0, 0.0);
    h.state_mut().recalculate_all();
    h.run();
    let rows = h.state().work.doc.pieces().rows();
    let (first, second) = (rows[0].id, rows[1].id);
    let across = |moves: &[toolpath::Move]| {
        let cut: Vec<f64> = moves.iter().filter(|m| m.p[2] < -1e-9).map(|m| m.p[0]).collect();
        (cut.iter().copied().fold(f64::MAX, f64::min), cut.iter().copied().fold(f64::MIN, f64::max))
    };
    let whole = across(&h.state().work.doc.toolpaths[1].moves);
    assert!(whole.1 - whole.0 > 4.0, "the shared toolpath cuts both");
    let kept = h.state().work.doc.toolpaths[1].moves.clone();
    let made = h.state_mut().piece_toolpaths(first, None).unwrap();
    assert_eq!(made.len(), 2);
    let (lo, hi) = across(&made[1].moves);
    assert!(hi - lo < 3.0 && hi < 6.0, "the first alone: {lo} to {hi}");
    let (lo2, _) = across(&h.state_mut().piece_toolpaths(second, None).unwrap()[1].moves);
    assert!(lo2 > lo + 3.0, "the second alone");
    assert!(std::sync::Arc::ptr_eq(&kept, &h.state().work.doc.toolpaths[1].moves), "the project's toolpath is untouched");
    let text = h.state_mut().piece_gcode(first, None, "piece").unwrap();
    assert!(text.len() < h.state().gcode_text(None).unwrap().len());
    // Only ticked toolpaths, and none that cut it means no file.
    for t in &mut h.state_mut().work.doc.toolpaths {
        t.visible = false;
    }
    assert!(h.state_mut().piece_gcode(first, None, "piece").is_err());
    assert_eq!(h.state_mut().piece_toolpaths(first, Some(0)).unwrap().len(), 1);
}

#[test]
fn the_save_form_can_choose_one_piece() {
    let (mut h, _, _, _) = cut_piece();
    let first = h.state().work.doc.pieces().rows()[0].id;
    h.state_mut().machining.right = RightMode::Save;
    h.run();
    h.state_mut().machining.machine_files.save_piece = Some(first);
    h.run();
    // A piece that's gone isn't kept as the choice.
    h.state_mut().work.selection.shapes = h.state().work.doc.pieces().rows()[0].shapes.clone();
    h.state_mut().release_piece();
    h.run();
    assert_eq!(h.state().machining.machine_files.save_piece, None);
}

#[test]
fn merging_real_toolpaths_keeps_every_cut_and_makes_a_machine_file() {
    let mut h = job_with_square([1.0, 1.0]);
    let tool = toolpath::default_tools().remove(0);
    let squares = |size: f64| vec![Path::closed(rect([2.5, 2.5], size, size, 0.0)), Path::closed(rect([7.5, 2.5], size, size, 0.0))];
    let (machine, job) = {
        let d = &h.state().work.doc;
        (d.machine_on_job(), JobSize::new(d.job.width, d.job.height, d.job.thickness))
    };
    for (kind, name, depth, paths) in [(OpKind::Pocket, "Inside", 0.1, squares(1.0)), (OpKind::Profile, "Around", 0.4, squares(3.0))] {
        let op = toolpath::blank_op(kind, name.into(), tool.clone(), depth, paths);
        let moves = toolpath::generate(&op, machine, &job, None).unwrap();
        assert!(!moves.is_empty());
        h.state_mut().work.doc.toolpaths.push(crate::project::Toolpath {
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
    let list = &h.state().work.doc.toolpaths;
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
    let chosen = [&h.state().work.doc.toolpaths[2]];
    let file = h.state().gcode_from(&chosen, "merged.nc");
    assert!(file.is_some_and(|f| f.lines().count() as f64 > cutting(&moves) as f64 / 2.0));
}

#[test]
fn saving_stops_on_a_danger_until_told_to_go_on() {
    let mut h = job_with_square([3.0, 3.0]);
    let mut op = toolpath::blank_op(toolpath::OpKind::Profile, "Around".into(), toolpath::default_tools().remove(0), 0.25, Vec::new());
    op.tool.feed = 0.0;
    let moves = vec![
        Move { p: [0.0, 0.0, 0.8], rapid: true, join: false },
        Move { p: [1.0, 1.0, -0.1], rapid: false, join: false },
        Move { p: [2.0, 1.0, -0.1], rapid: false, join: false },
        Move { p: [0.0, 0.0, 0.8], rapid: true, join: false },
    ];
    h.state_mut().work.doc.toolpaths.push(crate::project::Toolpath {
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
    assert!(h.state().machining.checks.open);
    assert_eq!(h.state().machining.checks.for_save, Some(None));
    h.run();
    h.get_by_label("Danger");
    h.get_by_label("Save Anyway");
    // Opened from the menu, it's only a look: nothing to save.
    h.state_mut().machining.checks.for_save = None;
    h.run();
    assert!(h.query_by_label("Save Anyway").is_none());
}

#[test]
fn a_file_can_start_again_from_a_cut() {
    let mut h = harness();
    h.state_mut().load_sample();
    h.run();
    let profile = h.state().work.doc.toolpaths.iter().position(|t| toolpath::cuts_of(&t.moves, 0).len() >= 2).unwrap();
    let cuts = toolpath::cuts_of(&h.state().work.doc.toolpaths[profile].moves, 0);
    assert!(cuts.len() >= 2, "{}", cuts.len());
    let whole = h.state().gcode_text(None).unwrap();
    h.state_mut().machining.machine_files.resume.from = Some((profile, 1));
    let from = h.state().gcode_text(None).unwrap();
    h.state_mut().machining.machine_files.resume.from = None;
    assert!(from.lines().count() < whole.lines().count(), "a shorter file once started later");
    // It still comes from the clearance height down to where the second cut begins.
    let entry = cuts[1].moves[0].p;
    let moves = toolpath::moves_from_cut(
        &h.state().work.doc.toolpaths[profile].moves,
        1,
        h.state().work.doc.machine_on_job(),
        h.state().work.doc.toolpaths[profile].op.tool.metric,
    );
    let safe = h.state().work.doc.machine_on_job().safe_z();
    assert!(moves.iter().any(|m| m.rapid && m.p == [entry[0], entry[1], safe]));
    assert_eq!(moves.iter().filter(|m| !m.rapid).count(), cuts[1..].iter().map(|c| c.moves.len() - 1).sum::<usize>());
    h.state_mut().machining.machine_files.resume.open = true;
    h.run();
    h.get_by_label("Save From Here...");
}

/// The person's request: the sheets beside the material's size at the top right, and each sheet's
/// machine file saved at once, each with its own origin.
#[test]
fn sheets_at_the_top_and_a_file_for_each() {
    let mut h = job_with_square([5.0, 5.0]);
    let tp = |sheet: u8, name: &str| {
        let mut op = toolpath::blank_op(toolpath::OpKind::Profile, name.into(), toolpath::default_tools()[0].clone(), 0.5, Vec::new());
        op.merged = true;
        let moves = std::sync::Arc::new(vec![
            Move { p: [0.0, 0.0, 0.8], rapid: true, join: false },
            Move { p: [2.0, 2.0, 0.2], rapid: true, join: false },
            Move { p: [2.0, 2.0, -0.1], rapid: false, join: false },
            Move { p: [3.0, 2.0, -0.1], rapid: false, join: false },
            Move { p: [3.0, 2.0, 0.8], rapid: true, join: false },
        ]);
        crate::project::Toolpath {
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
    h.state_mut().work.doc.toolpaths.push(tp(0, "First"));
    h.state_mut().add_sheet();
    // The second sheet's zero is in its middle.
    h.state_mut().work.doc.job.datum = crate::project::Datum::Centre;
    h.state_mut().work.doc.toolpaths.push(tp(1, "Second"));
    h.state_mut().rename_sheet(1, "Walnut");
    h.run();
    // The chip says which sheet is shown; its list shows another.
    click(&mut h, "Sheets");
    // The list shows each sheet with its size.
    h.get_by_label_contains("Walnut   ");
    h.get_by_label_contains("Sheet 1   ").click();
    h.run();
    assert_eq!(h.state().work.doc.active_sheet, 0);
    // One file for each sheet, each from its own toolpaths and measured from its own zero.
    let mut problems = Vec::new();
    let files = h.state_mut().sheet_files("job", &mut problems);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(files.iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), ["Sheet 1", "Walnut"]);
    let (w, ht) = (h.state().work.doc.sheets().job(1).width, h.state().work.doc.sheets().job(1).height);
    let x_of = |text: &str| -> f64 {
        let line =
            text.lines().find(|l| l.contains("X3") || l.contains(&format!("X{}", crate::cam::toolpath::trim(3.0 - w / 2.0)))).unwrap_or("");
        line.split_whitespace().find_map(|t| t.strip_prefix('X')).and_then(|v| v.parse().ok()).unwrap_or(f64::NAN)
    };
    assert!((x_of(&files[0].1) - 3.0).abs() < 1e-3, "{}", files[0].1);
    assert!((x_of(&files[1].1) - (3.0 - w / 2.0)).abs() < 1e-3, "{}", files[1].1);
    let _ = ht;
    // Working them out leaves the sheet shown as it was.
    assert_eq!(h.state().work.doc.active_sheet, 0);
    assert_eq!(h.state().work.doc.job.datum, h.state().work.doc.sheets().job(0).datum);
    // A clearance height in the material: no sheet's file is made, and each says why.
    h.state_mut().work.doc.machine = h.state().work.doc.machine.with_safe_z(0.0);
    assert!(h.state_mut().sheet_files("job", &mut problems).is_empty());
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert!(problems.iter().all(|p| p.contains("clearance height")), "{problems:?}");
}

/// Saving in batches, as the person asked: the visible toolpaths, a file for each run with the
/// same tool, in list order, none with a tool change in it.
#[test]
fn one_machine_file_for_each_tool() {
    let mut h = square_with_profile();
    let first = h.state().work.doc.toolpaths[0].clone();
    let mut same = first.clone();
    same.op.name = "Profile same tool".into();
    let mut other = first.clone();
    other.op.name = "Profile other tool".into();
    other.op.tool.dia *= 2.0;
    other.op.tool.name = "Bigger".into();
    h.state_mut().work.doc.toolpaths.extend([same, other]);
    assert_eq!(h.state().tool_files(), vec![vec![0, 1], vec![2]]);
    h.state_mut().machining.right = RightMode::Save;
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
    assert!(h.state().work.doc.toolpaths.iter().all(|t| t.visible));
}

/// The first machine file on a computer waits for a post processor to be chosen: none is picked
/// by default, and once one is, the choice holds.
#[test]
fn the_first_machine_file_waits_for_a_chosen_format() {
    let mut h = square_with_profile();
    h.state_mut().machining.machine_files.posts.never_chosen = true;
    h.state_mut().machining.right = RightMode::Save;
    h.state_mut().machining.right_open = true;
    h.run();
    h.get_by_value("Choose your machine's format");
    assert!(h.get_by_label("Save the file...").accesskit_node().is_disabled(), "nothing written for a machine nobody chose");
    // Asked for from elsewhere, the form comes up instead.
    h.state_mut().save_gcode_dialog();
    assert!(h.state().work.notices.message.as_ref().is_some_and(|m| m.contains("format first")));
    h.state_mut().work.notices.message = None;
    h.run();
    // Choosing one, even the first of the list, counts.
    h.get_by_value("Choose your machine's format").click();
    h.run();
    let first = h.state().machining.machine_files.posts.name(h.state().machining.machine_files.posts.order()[0]);
    h.get_by_label(first.as_str()).click();
    h.run();
    assert!(!h.state().machining.machine_files.posts.never_chosen);
    assert!(!h.get_by_label("Save the file...").accesskit_node().is_disabled());
}
