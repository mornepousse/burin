//! The toolpath forms: what each kind needs, picking shapes, the list, allowances, no-go zones.

use super::*;

#[test]
fn every_toolpath_form_opens_and_explains_what_it_needs() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().machining.right_open = true;
    h.run();
    for label in [
        "Profile toolpath",
        "Pocket toolpath",
        "Drill toolpath",
        "Quick engrave toolpath",
        "V-Carve toolpath",
        "Prism carve toolpath",
        "Moulding toolpath",
        "3D roughing toolpath",
        "3D finishing toolpath",
    ] {
        click(&mut h, label);
        assert!(matches!(h.state().machining.right, RightMode::Op { .. }), "{label}");
        click(&mut h, "Calculate");
        assert!(matches!(&h.state().machining.right, RightMode::Op { error: Some(_), .. }), "{label} needs something first");
        // Close appears once the left form is shut.
        h.get_all_by_label("Close").last().unwrap().click();
        h.run();
        assert!(matches!(h.state().machining.right, RightMode::List), "{label}");
    }
}

#[test]
fn texture_needs_no_selection_and_save_form_lists_it() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().machining.right_open = true;
    h.run();
    click(&mut h, "Texture toolpath");
    click(&mut h, "Calculate");
    assert_eq!(h.state().work.doc.toolpaths.len(), 1);
    assert_eq!(h.state().work.doc.toolpaths[0].op.name, "Texture 1");
    h.state_mut().machining.right = RightMode::Save;
    h.run();
    h.get_by_label("Save the file...");
    assert!(h.state().gcode_text(None).unwrap().contains("Toolpath: Texture 1"));
}

#[test]
fn all_holes_of_one_size_can_be_resized_from_the_form() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    for x in [2.0, 4.0, 6.0] {
        let (c, r) = ([x, 3.0], 0.08);
        h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle(c, r))], Prim::Circle { c, r });
    }
    let (c, r) = ([5.0, 7.0], 1.0);
    h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle(c, r))], Prim::Circle { c, r });
    h.run();
    click(&mut h, "Modify several shapes");
    click(&mut h, "3 ×  Circle, diameter 0.16 inches");
    assert_eq!(h.state().work.selection.shapes.len(), 3);
    match &mut h.state_mut().drawing.in_hand.form {
        LeftForm::Xform(f) => {
            assert!((f.bulk_d - 0.16).abs() < 1e-3, "starts from their size");
            f.bulk_d = 0.25;
        }
        other => panic!("{other:?}"),
    }
    h.run();
    click(&mut h, "Apply to All Selected");
    let radii: Vec<f64> = h.state().work.doc.vectors.iter().map(|v| crate::geom::as_circle(&v.paths[0]).unwrap().1).collect();
    assert!((radii[0] - 0.125).abs() < 1e-3 && (radii[2] - 0.125).abs() < 1e-3, "{radii:?}");
    assert!((radii[3] - 1.0).abs() < 1e-3, "the big circle is left alone");
}

#[test]
fn a_flute_and_a_chamfer_calculate_from_the_toolpath_panel() {
    for kind in [OpKind::Flute, OpKind::Chamfer] {
        let mut h = harness();
        click(&mut h, "Start a new project");
        click(&mut h, "OK");
        let line = crate::geom::Path::open(vec![[2.0, 2.0], [8.0, 8.0]]);
        let id = h.state_mut().work.doc.add_vector(vec![line], Prim::Free);
        h.state_mut().work.selection.shapes = vec![id];
        h.state_mut().start_op(kind);
        h.run();
        click(&mut h, "Calculate");
        assert_eq!(h.state().work.doc.toolpaths.len(), 1, "{kind:?}");
        assert!(!h.state().work.doc.toolpaths[0].moves().is_empty());
    }
}

#[test]
fn the_selector_chooses_by_kind_and_keeps_following_the_drawing() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let hole = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle([2.0, 2.0], 0.2))], Prim::Free);
    let plate =
        h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([5.0, 5.0], 2.0, 2.0, 0.0))], Prim::Free);
    h.run();
    h.get_all_by_label("Toolpaths").last().unwrap().click();
    h.run();
    click(&mut h, "Profile toolpath");
    // The button is at the foot of the form, below the fold.
    scroll_down_form(&mut h);
    click(&mut h, "Pick by kind...");
    click(&mut h, "Closed Vectors...");
    assert_eq!(h.state().work.selection.shapes, [hole, plate]);
    click(&mut h, "Only Circles");
    assert_eq!(h.state().work.selection.shapes, [hole], "follows the filters at once");
    click(&mut h, "Associate with toolpath");
    h.get_all_by_label("Close").last().unwrap().click();
    h.run();
    assert!(h.state().machining.tp_list.selector_dialog.is_none());
    // A circle drawn afterwards is picked up by the next calculation.
    let later = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle([7.0, 2.0], 0.2))], Prim::Free);
    h.run();
    click(&mut h, "Calculate");
    assert_eq!(h.state().work.doc.toolpaths[0].op.source, [hole, later]);
}

#[test]
fn opening_a_toolpath_selects_its_shapes_again() {
    let (mut h, id) = profile_of_square();
    h.state_mut().work.selection.shapes.clear();
    h.run();
    h.state_mut().edit_toolpath();
    h.run();
    assert_eq!(h.state().work.selection.shapes, [id]);
    // Calculating straight away keeps it on the same shape.
    click(&mut h, "Calculate");
    assert_eq!(h.state().work.doc.toolpaths[0].op.source, [id]);
}

#[test]
fn opening_a_toolpath_forgets_other_shapes_that_were_selected() {
    let (mut h, id) = profile_of_square();
    let other = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle([8.0, 8.0], 0.5))], Prim::Free);
    h.state_mut().work.selection.shapes = vec![other];
    h.state_mut().edit_toolpath();
    assert_eq!(h.state().work.selection.shapes, [id], "not the circle that happened to be selected");
    // And another shape can still be chosen while in it.
    h.state_mut().work.selection.shapes = vec![other];
    h.run();
    click(&mut h, "Calculate");
    assert_eq!(h.state().work.doc.toolpaths[0].op.source, [other]);
}

#[test]
fn the_list_shows_what_kind_each_toolpath_is() {
    let mut h = job_with_square([5.0, 5.0]);
    h.get_all_by_label("Toolpaths").last().unwrap().click();
    h.run();
    click(&mut h, "Profile toolpath");
    click(&mut h, "Calculate");
    h.state_mut().machining.right = RightMode::Op {
        op: Box::new(crate::cam::toolpath::blank_op(
            crate::cam::toolpath::OpKind::Pocket,
            "P".into(),
            crate::cam::toolpath::default_tools()[0].clone(),
            0.1,
            Vec::new(),
        )),
        editing: None,
        tab: 0,
        error: None,
    };
    h.run();
    click(&mut h, "Calculate");
    h.state_mut().layout.view3d = false;
    h.state_mut().machining.right = RightMode::List;
    h.run();
    h.get_by_label("Profile cut");
    assert!(h.query_all_by_label("Pocket").count() >= 1);
}

#[test]
fn rates_can_be_shown_per_minute_or_per_second_and_stay_per_minute_inside() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().work.doc.set_units(Units::Mm);
    h.run();
    h.get_all_by_label("Toolpaths").last().unwrap().click();
    h.run();
    click(&mut h, "Profile toolpath");
    h.state_mut().machining.tp_list.edit_passes = true;
    if let RightMode::Op { op, .. } = &mut h.state_mut().machining.right {
        op.tool.feed = 3000.0;
    }
    h.run();
    assert!(h.get_all_by_label("mm/min").next().is_some());
    click(&mut h, "mm/s");
    let RightMode::Op { op, .. } = &h.state().machining.right else { panic!() };
    assert!(op.tool.per_second);
    assert_eq!(op.tool.feed, 3000.0, "showing it another way doesn't change it");
    assert!(h.get_all_by_value("50.0").next().is_some(), "3000 mm/min is shown as 50 mm/s");
    // The G-code's feed is still per minute.
    click(&mut h, "Calculate");
    h.state_mut().machining.machine_files.posts.index = 1;
    let a = h.state();
    assert!(a.work.doc.toolpaths[0].op.tool.per_second);
    let text = a.gcode_text_named(Some(0), "x").unwrap_or_default();
    assert!(text.contains("F3000"), "{}", &text[..text.len().min(500)]);
}

#[test]
fn a_textures_maximums_and_stepover_can_be_sums() {
    let mut h = job_with_square([4.0, 4.0]);
    h.state_mut().work.doc.variables = vec![crate::formula::Variable { name: "grain".into(), value: 0.3 }].into();
    h.state_mut().start_op(crate::cam::toolpath::OpKind::Texture);
    if let RightMode::Op { op, .. } = &mut h.state_mut().machining.right {
        op.tex_length[1] = 0.417;
    }
    h.run();
    h.get_all_by_value("0.417").next().unwrap().focus();
    h.run();
    for _ in 0..6 {
        h.key_press(egui::Key::Backspace);
    }
    h.run();
    h.get_all_by_value("").find(|n| n.is_focused()).unwrap().type_text("{grain}*2");
    h.run();
    h.run();
    let RightMode::Op { op, .. } = &h.state().machining.right else { panic!("the toolpath form is open") };
    assert!((op.tex_length[1] - 0.6).abs() < 1e-9, "worked out: {}", op.tex_length[1]);
    assert_eq!(op.formulas.texture_length, "{grain}*2");
    let mut op = op.clone();
    op.formulas.texture_depth = "{grain}/3".into();
    op.formulas.stepover = "{grain}/2".into();
    let context = h.state().work.doc.variables.context(&h.state().work.doc.job);
    assert!(op.formulas.apply(&mut op.clone(), &context).unwrap());
    op.formulas.clone().apply(&mut op, &context).unwrap();
    assert!((op.tex_cut[1] - 0.1).abs() < 1e-9 && (op.stepover - 0.15).abs() < 1e-9);
    assert!(op.formulas.uses("grain"));
}

/// With a toolpath's form open, the shapes to cut can still be picked: the look-alikes of the one
/// picked, then a whole group of shapes alike, then another added with Shift and taken away again.
#[test]
fn the_shapes_to_cut_are_picked_from_the_toolpath_form() {
    let mut h = job_with_square([5.0, 5.0]);
    let square = h.state().work.selection.shapes[0];
    let holes: Vec<u64> = [[2.0, 2.0], [8.0, 2.0], [2.0, 8.0]]
        .iter()
        .map(|c| {
            h.state_mut()
                .work
                .doc
                .add_vector(vec![crate::geom::Path::closed(crate::geom::circle(*c, 0.25))], Prim::Circle { c: *c, r: 0.25 })
        })
        .collect();
    h.state_mut().work.selection.shapes = vec![holes[0]];
    h.state_mut().start_op(crate::cam::toolpath::OpKind::Pocket);
    h.run();
    // The form's own button (the drawing tab may show one too).
    let at = h.get_all_by_label("Select similar shapes").map(|n| n.rect().center()).max_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
    click_at(&mut h, at);
    let mut picked = h.state().work.selection.shapes.clone();
    picked.sort();
    assert_eq!(picked, holes);
    click(&mut h, "Pick by groups of shapes alike");
    // The square's own line picks it alone.
    let line = h.get_by_label_contains("1 × ").rect().center();
    click_at(&mut h, line);
    assert_eq!(h.state().work.selection.shapes, vec![square]);
    // Shift adds the holes' line, then takes it away again.
    let holes_line = h.get_by_label_contains("3 × ").rect().center();
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::SHIFT));
    click_at(&mut h, holes_line);
    assert_eq!(h.state().work.selection.shapes.len(), 4);
    click_at(&mut h, holes_line);
    assert_eq!(h.state().work.selection.shapes, vec![square]);
    assert!(matches!(h.state().machining.right, RightMode::Op { .. }), "the form stays open");
    // Calculated now, the toolpath cuts the shapes picked from its form.
    click_at(&mut h, holes_line);
    h.state_mut().calculate_op();
    h.run();
    assert_eq!(h.state().work.doc.toolpaths.last().unwrap().op.paths.len(), 4);
}

/// A new V-Carve starts with a tool it can carve with, never an end mill or a drill.
#[test]
fn a_new_vcarve_starts_with_a_carving_tool() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().start_op(crate::cam::toolpath::OpKind::VCarve);
    h.run();
    let RightMode::Op { op, .. } = &h.state().machining.right else { panic!("the form is open") };
    assert!(crate::ui::toolpaths::op_cards::vcarve_can_use(op.tool.kind), "{:?}", op.tool.kind);
}

/// A V-Carve clears its flats with an end mill, a ball nose or an engraving tool, never a V-bit
/// or a drill.
#[test]
fn a_vcarve_clearing_tool_is_flat_round_or_engraving() {
    use crate::model3d::relief::ToolKind::*;
    use crate::ui::toolpaths::op_cards::vcarve_clearing_can_use as ok;
    assert!(ok(EndMill) && ok(BallNose) && ok(Engraving));
    assert!(!ok(VBit) && !ok(Drill));
}

/// The person's request: allowances are made explicit. The form says what an allowance does to
/// the part, the list shows it beside the toolpath, and the job sheet gives it.
#[test]
fn allowances_are_spelled_out() {
    assert_eq!(allowance_says(0.0, AllowanceOn::Part, "mm"), "No allowance: cut to the size drawn.");
    assert_eq!(
        allowance_says(0.5, AllowanceOn::Part, "mm"),
        "0.5 mm left on the wall: the part comes out 1.0 mm bigger across, for a finishing pass."
    );
    assert_eq!(
        allowance_says(-0.1, AllowanceOn::Hole, "mm"),
        "0.1 mm past the line: the hole comes out 0.2 mm bigger across (for an easy fit)."
    );
    assert!(allowance_says(0.3, AllowanceOn::Pocket, "mm").contains("pocket comes out 0.6 mm smaller"));
    let mut h = job_with_square([1.0, 1.0]);
    two_parts_in_two_toolpaths(&mut h);
    let unit = h.state().work.doc.job.unit();
    h.state_mut().work.doc.toolpaths[1].op.allowance = 0.25;
    h.state_mut().layout.persona = crate::ui::app::Persona::Machining;
    h.state_mut().machining.right_open = true;
    h.state_mut().machining.right = RightMode::List;
    h.run();
    // Beside the toolpath in the list.
    h.get_by_label(&format!("+0.25 {unit}"));
    // In the job sheet.
    let sheet = h.state().job_sheet_html("job");
    assert!(sheet.contains(&format!("+0.25 {unit}")) && sheet.contains("left on the wall"), "{sheet}");
    // In the form, with what it does.
    h.state_mut().work.selection.toolpath = Some(1);
    h.state_mut().edit_toolpath();
    h.run();
    assert!(h.get_all_by_label_contains("left on the wall").next().is_some());
}

/// No-go zones, as the person asked: fast moves in the machine file go round a clamp between the
/// start and the part; a zone over the cut is pointed out before saving.
#[test]
fn fast_moves_go_round_no_go_zones_and_cuts_inside_are_pointed_out() {
    let mut h = square_with_profile();
    let plain = h.state().gcode_text(None).unwrap();
    let start = h.state().work.doc.toolpaths[0].moves().iter().find(|m| !m.rapid).map(|m| m.p).unwrap();
    let home = h.state().work.doc.machine_on_job().home();
    // A small clamp halfway along the straight way from home to the start of the cut.
    let mid = [(home[0] + start[0]) / 2.0, (home[1] + start[1]) / 2.0];
    let clamp = crate::geom::Path::closed(crate::geom::rect(mid, 0.3, 0.3, 0.0));
    h.state_mut().work.doc.no_go = vec![clamp.clone()];
    let round = h.state().gcode_text(None).unwrap();
    assert!(round.lines().count() > plain.lines().count(), "the fast move went round");
    // No fast move in the file passes over the clamp.
    let dia = h.state().work.doc.toolpaths[0].op.tool.dia;
    let mut at = [home[0], home[1]];
    for line in round.lines() {
        let word = |c: char| line.split_whitespace().find_map(|w| w.strip_prefix(c).and_then(|v| v.parse::<f64>().ok()));
        let next = [word('X').unwrap_or(at[0]), word('Y').unwrap_or(at[1])];
        if line.starts_with("G0") {
            for k in 0..=20 {
                let t = k as f64 / 20.0;
                let p = [at[0] + (next[0] - at[0]) * t, at[1] + (next[1] - at[1]) * t];
                let away = ((p[0] - mid[0]).abs() - 0.15).max(0.0).hypot(((p[1] - mid[1]).abs() - 0.15).max(0.0));
                assert!(away > dia / 2.0 - 0.01, "{line}: {p:?} is {away} from the clamp");
            }
        }
        at = next;
    }
    // The time follows the longer way.
    let t = h.state().work.doc.toolpaths[0].clone();
    let rapid = crate::cam::toolpath::RAPID_RATE_MM;
    let with_zone = h.state().toolpath_seconds(&t, rapid);
    h.state_mut().work.doc.no_go.clear();
    assert!(with_zone >= h.state().toolpath_seconds(&t, rapid));
    // A zone over the cut itself: pointed out before cutting.
    h.state_mut().work.doc.no_go = vec![crate::geom::Path::closed(crate::geom::rect(start[..2].try_into().unwrap(), 0.2, 0.2, 0.0))];
    let found = crate::ui::toolpaths::checks::check_all(h.state(), None);
    assert!(
        found.iter().any(|f| f.level == crate::project::toolpaths::Level::Danger && f.text.contains("no-go zone")),
        "{:?}",
        found.iter().map(|f| &f.text).collect::<Vec<_>>()
    );
    // The window opens from the Toolpaths menu and takes selected closed shapes.
    h.state_mut().machining.no_go_open = true;
    h.state_mut().work.doc.no_go.clear();
    h.run();
    click(&mut h, "Use the selected closed shapes");
    assert_eq!(h.state().work.doc.no_go.len(), 1, "the square selected");
}

/// A V-carve inlay, as the person asked: the pocket on this sheet with its flat bottom, and the
/// plug, turned over in a frame, on a new sheet, started lower by the glue gap.
#[test]
fn a_vcarve_inlay_makes_the_pocket_and_the_plug() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().open_inlay();
    h.run();
    h.get_by_label("Make the pocket and the plug");
    let mut form = h.state().machining.tp_tools.inlay.clone().unwrap();
    (form.pocket_depth, form.gap, form.margin) = (0.2, 0.1, 0.4);
    h.state_mut().make_inlay(&form).unwrap();
    let t = &h.state().work.doc.toolpaths;
    assert_eq!(t.len(), 2);
    let (pocket, plug) = (&t[0], &t[1]);
    assert!(pocket.op.name.contains("pocket") && plug.op.name.contains("plug"));
    assert_eq!((pocket.sheet, plug.sheet), (0, 1), "the plug on a sheet of its own");
    let lowest = |t: &crate::project::Toolpath| t.moves().iter().filter(|m| !m.rapid).map(|m| m.p[2]).fold(0.0, f64::min);
    assert!((lowest(pocket) + 0.2).abs() < 1e-6, "{}", lowest(pocket));
    assert!((lowest(plug) + 0.3).abs() < 1e-6, "the gap then the pocket's depth: {}", lowest(plug));
    // The plug's frame and turned-over square are on the new sheet; the plug cuts round the square.
    let on_new: Vec<&crate::project::Vector> = h.state().work.doc.vectors.iter().filter(|v| v.sheet == 1).collect();
    assert_eq!(on_new.len(), 2);
    assert!(
        plug.moves().iter().filter(|m| !m.rapid && m.p[2] < -0.1).all(|m| (m.p[0] - 5.0).abs() >= 0.95 || (m.p[1] - 5.0).abs() >= 0.95),
        "nothing taken from the plug itself"
    );
    // Without a selection it says why.
    h.state_mut().work.selection.shapes.clear();
    assert!(h.state_mut().make_inlay(&form).unwrap_err().contains("Select"));
}

/// In a two-sided job, a toolpath moves to the other face from its right-click menu.
#[test]
fn a_toolpath_moves_to_the_other_face() {
    let mut h = square_with_profile();
    h.state_mut().move_toolpath_to_other_face(0);
    assert_eq!(h.state().work.doc.toolpaths[0].face, 0, "only in a two-sided job");
    h.state_mut().work.doc.job.two_sided = true;
    h.state_mut().move_toolpath_to_other_face(0);
    assert_eq!(h.state().work.doc.toolpaths[0].face, 1);
    assert!(!h.state().work.doc.side().has_toolpath(&h.state().work.doc.toolpaths[0]), "no longer on the face shown");
    h.state_mut().do_undo();
    assert_eq!(h.state().work.doc.toolpaths[0].face, 0);
}
