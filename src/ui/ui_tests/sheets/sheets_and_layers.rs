//! Several sheets, each with its shapes, toolpaths and material; layers of a piece.

use super::*;

#[test]
fn a_piece_leaves_every_shape_on_its_own_layer() {
    let mut h = job_with_square([3.0, 3.0]);
    let outline = h.state().work.doc.vectors[0].id();
    h.state_mut().work.doc.layers.push(crate::project::Layer::named("Holes"));
    h.state_mut().work.doc.layers.push(crate::project::Layer::named("Third"));
    h.state_mut().work.doc.active_layer = 1;
    let c = [3.0, 3.0];
    let hole =
        h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle(c, 0.25))], Prim::Circle { c, r: 0.25 });
    h.state_mut().work.doc.active_layer = 2;
    let layer = |h: &Harness<'static, App>, id: u64| h.state().work.doc.vectors.iter().find(|v| v.id() == id).unwrap().layer;
    let (first, second) = (layer(&h, outline), layer(&h, hole));
    assert_ne!(first, second);
    h.state_mut().work.selection.shapes = vec![outline, hole];
    h.run();
    click(&mut h, "Make Piece");
    assert_eq!((layer(&h, outline), layer(&h, hole)), (first, second), "made directly");
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert_eq!((layer(&h, outline), layer(&h, hole)), (first, second), "after moving");
    click(&mut h, "Release Piece");
    assert_eq!((layer(&h, outline), layer(&h, hole)), (first, second), "after releasing");
    // A simple group holds them on one layer for now, but a piece made from it gives them back.
    h.state_mut().work.selection.shapes = vec![outline, hole];
    h.run();
    click(&mut h, "Group");
    assert_eq!(h.state().work.doc.vectors[0].layer, 2, "the active one, as they had none in common");
    click(&mut h, "Make Piece");
    assert_eq!((layer(&h, outline), layer(&h, hole)), (first, second), "made from a group");
}

/// Several sheets: each has its own shapes and toolpaths, only the one showing is seen and cut,
/// shapes can be sent to another, and deleting a sheet takes its shapes with it.
#[test]
fn sheets_keep_their_own_shapes_and_toolpaths() {
    let mut h = job_with_square([5.0, 5.0]);
    let first = h.state().work.doc.vectors[0].id();
    assert_eq!(h.state().work.doc.sheets().count(), 1);
    h.state_mut().add_sheet();
    assert_eq!((h.state().work.doc.sheets().count(), h.state().work.doc.active_sheet), (2, 1));
    let doc = &h.state().work.doc;
    assert!(!doc.sight().shows(&doc.vectors[0]), "the first sheet's square is not on the second");
    let second =
        h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([3.0, 3.0], 1.0, 1.0, 0.0))], Prim::Free);
    let on = |h: &Harness<'static, App>, id: u64| h.state().work.doc.vectors.iter().find(|v| v.id() == id).map(|v| v.sheet);
    assert_eq!(on(&h, second), Some(1));
    // A toolpath made now belongs to this sheet.
    h.state_mut().work.doc.toolpaths.push(crate::project::Toolpath::new(
        crate::cam::toolpath::blank_op(
            crate::cam::toolpath::OpKind::Profile,
            "p".into(),
            crate::cam::toolpath::default_tools()[0].clone(),
            0.1,
            Vec::new(),
        ),
        [0, 0, 0],
        0,
        1,
    ));
    assert!(h.state().work.doc.side().has_toolpath(&h.state().work.doc.toolpaths[0]));
    h.state_mut().show_sheet(0);
    assert!(!h.state().work.doc.side().has_toolpath(&h.state().work.doc.toolpaths[0]));
    // Send the square to sheet 2, then delete sheet 2: both shapes and the toolpath go.
    h.state_mut().work.selection.shapes = vec![first];
    h.state_mut().move_selected_to_sheet(1);
    assert_eq!(on(&h, first), Some(1));
    h.state_mut().show_sheet(1);
    h.state_mut().delete_sheet();
    assert_eq!(h.state().work.doc.sheets().count(), 1);
    assert!(h.state().work.doc.vectors.is_empty() && h.state().work.doc.toolpaths.is_empty());
    h.state_mut().do_undo();
    assert_eq!((h.state().work.doc.sheets().count(), h.state().work.doc.vectors.len()), (2, 2));
}

/// The person's request: each sheet has its own material and origin, all sheets show side by side
/// (the others greyed, with their shapes and toolpaths), and a click on a greyed one works on it.
#[test]
fn each_sheet_has_its_own_material_and_they_lie_side_by_side() {
    let mut h = job_with_square([5.0, 5.0]);
    let (w0, t0) = (h.state().work.doc.job.width(), h.state().work.doc.job.thickness());
    h.state_mut().add_sheet();
    // A new sheet starts as the one it was added from, then gets its own board and zero.
    assert_eq!(h.state().work.doc.job.width(), w0);
    h.state_mut().work.doc.job.set_width(w0 / 2.0);
    h.state_mut().work.doc.job.set_thickness(t0 / 4.0);
    h.state_mut().work.doc.job.datum = crate::project::Datum::Centre;
    h.state_mut().show_sheet(0);
    assert_eq!((h.state().work.doc.job.width(), h.state().work.doc.job.thickness()), (w0, t0), "the first sheet's own board");
    assert_ne!(h.state().work.doc.job.datum, crate::project::Datum::Centre);
    assert_eq!(h.state().work.doc.sheets().job(1).width(), w0 / 2.0);
    assert!(!h.state().work.doc.sheets().same_material(1));
    // Saved and read back, each sheet keeps its own.
    let text = serde_json::to_string(&h.state().work.doc).unwrap();
    let back: crate::project::Doc = serde_json::from_str(&text).unwrap();
    assert_eq!((back.job.width(), back.sheets().job(1).width(), back.sheets().job(1).thickness()), (w0, w0 / 2.0, t0 / 4.0));
    // Changing the units changes every sheet's.
    let other =
        if h.state().work.doc.job.units == crate::project::Units::Mm { crate::project::Units::Inches } else { crate::project::Units::Mm };
    h.state_mut().work.doc.set_units(other);
    let k = h.state().work.doc.job.width() / w0;
    assert!((h.state().work.doc.sheets().job(1).width() - w0 / 2.0 * k).abs() < 1e-9);
    let other =
        if h.state().work.doc.job.units == crate::project::Units::Mm { crate::project::Units::Inches } else { crate::project::Units::Mm };
    h.state_mut().work.doc.set_units(other);
    // The view takes in both sheets, the second to the right of the first.
    let view = h.state().drawing.view2d.camera.rect;
    h.state_mut().fit_view(view);
    h.run();
    let (a, b) = (h.state().sheet_rect(0), h.state().sheet_rect(1));
    assert!(b.left() > a.right() && (b.bottom() - a.bottom()).abs() < 0.5, "{a:?} {b:?}");
    let view = h.state().drawing.view2d.camera.rect;
    assert!(view.contains_rect(a) && view.contains_rect(b), "{view:?} {a:?} {b:?}");
    // A click on the greyed sheet works on it, where it was drawn.
    let at = b.center();
    let was = b;
    click_at(&mut h, at);
    assert_eq!(h.state().work.doc.active_sheet, 1);
    assert_eq!(h.state().work.doc.job.width(), w0 / 2.0);
    let now = h.state().sheet_rect(1);
    assert!((now.left() - was.left()).abs() < 0.5 && (now.top() - was.top()).abs() < 0.5, "it stays put: {was:?} {now:?}");
    assert!(h.state().sheet_at(h.state().sheet_rect(0).center()) == Some(0));
    // Deleting it brings back the first sheet's board.
    h.state_mut().delete_sheet();
    assert_eq!(h.state().work.doc.job.width(), w0);
}

/// The person's request, continued: the sheets have tabs along the bottom of the view; a tab
/// shows its sheet, and a sheet can be renamed and duplicated with its shapes and toolpaths.
#[test]
fn sheet_tabs_rename_and_duplicate() {
    let mut h = job_with_square([5.0, 5.0]);
    let square = h.state().work.doc.vectors[0].id();
    let mut op = crate::cam::toolpath::blank_op(
        crate::cam::toolpath::OpKind::Profile,
        "Outline".into(),
        crate::cam::toolpath::default_tools()[0].clone(),
        0.5,
        Vec::new(),
    );
    op.source = vec![square];
    h.state_mut().work.doc.toolpaths.push({
        let mut t = crate::project::Toolpath::new(op, [0, 0, 0], 0, 0);
        t.group = Some("Cuts".into());
        t
    });
    h.state_mut().work.doc.job.set_thickness(12.0);
    h.run();
    // One sheet: its tab, and + to add one.
    h.get_by_label("Sheet 1");
    click(&mut h, "Add a sheet of the job's size");
    assert_eq!(h.state().work.doc.active_sheet, 1);
    click(&mut h, "Sheet 1");
    assert_eq!(h.state().work.doc.active_sheet, 0);
    h.state_mut().rename_sheet(0, "Oak");
    h.run();
    h.get_by_label("Oak");
    assert_eq!(h.state().work.doc.sheets().name(1), "Sheet 2");
    // Duplicated: a third sheet with the same board, a copy of the square and of its toolpath,
    // which works on the copy.
    h.state_mut().duplicate_sheet(0);
    let doc = &h.state().work.doc;
    assert_eq!((doc.sheets().count(), doc.active_sheet), (3, 2));
    assert_eq!(doc.sheets().name(2), "Oak (copy)");
    assert_eq!(doc.job.thickness(), 12.0);
    let copy = doc.vectors.iter().find(|v| v.sheet == 2).expect("the square copied");
    assert_ne!(copy.id(), square);
    let tp = doc.toolpaths.iter().find(|t| t.sheet == 2).expect("the toolpath copied");
    assert_eq!(tp.op.source, vec![copy.id()]);
    assert_eq!(tp.group.as_deref(), Some("Cuts"));
    assert_eq!(doc.toolpaths.iter().filter(|t| t.sheet == 0).count(), 1, "the first sheet keeps its own");
    // Deleting the middle sheet keeps the names of the others with their sheets.
    h.state_mut().show_sheet(1);
    h.state_mut().delete_sheet();
    assert_eq!((h.state().work.doc.sheets().name(0), h.state().work.doc.sheets().name(1)), ("Oak".to_string(), "Oak (copy)".to_string()));
}

/// A toolpath moves to another sheet from its right-click menu, out of its group, and shows there.
#[test]
fn a_toolpath_moves_to_another_sheet() {
    let mut h = square_with_profile();
    h.state_mut().add_sheet();
    let other = h.state().work.doc.sheets().count() - 1;
    h.state_mut().work.doc.active_sheet = 0;
    h.state_mut().work.doc.toolpaths[0].group = Some("Parts".into());
    h.state_mut().move_toolpath_to_sheet(0, other);
    let t = &h.state().work.doc.toolpaths[0];
    assert_eq!((t.sheet as usize, t.group.clone()), (other, None));
    assert!(h.state().work.notices.status.contains("moved to"), "{}", h.state().work.notices.status);
    // Undo brings it back.
    h.state_mut().do_undo();
    assert_eq!(h.state().work.doc.toolpaths[0].sheet, 0);
}

/// A name the person typed for a layer must never reach a crash report, which may be sent away.
#[test]
fn a_layer_name_never_reaches_the_crash_report() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    click(&mut h, "Layers");
    click(&mut h, "Add New Layer...");
    h.state_mut().work.doc.layers[1].name = "Zq-Client-Kitchen".into();
    h.run();
    click(&mut h, "Lock Zq-Client-Kitchen");
    click(&mut h, "Show or hide Zq-Client-Kitchen");
    assert!(h.state().work.doc.layers[1].locked, "the click reached the padlock");
    let text = crate::ui::crash::base_report("Crash", "boom", "a.rs:1:1").text();
    assert!(text.contains("Last actions"), "{text}");
    assert!(!text.contains("Zq-Client-Kitchen"), "{text}");
}
