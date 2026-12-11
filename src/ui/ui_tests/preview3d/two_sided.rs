//! Two-sided jobs: each face's shapes, toolpaths and preview.

use super::*;

/// A two-sided job: 1 and 2 choose the side, what's drawn goes on the side in use, only that
/// side's shapes and toolpaths show and can be chosen, and the rulers turn orange underneath.
#[test]
fn a_two_sided_job_keeps_each_side_apart() {
    let mut h = job_with_square([5.0, 5.0]);
    let top = h.state().work.doc.vectors[0].id;
    h.state_mut().work.doc.job.two_sided = true;
    h.run();
    h.key_press(egui::Key::Num2);
    h.run();
    assert_eq!(h.state().work.doc.active_face, 1);
    assert!(h.query_by_label("Toggle Top / Bottom Side").is_some(), "the side button shows");
    let bottom = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle([3.0, 3.0], 1.0))], Prim::Free);
    assert_eq!(h.state().work.doc.vectors.iter().find(|v| v.id == bottom).unwrap().face, 1);
    // Select all takes only the bottom side's shape.
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run();
    assert_eq!(h.state().work.selection.shapes, vec![bottom]);
    // A toolpath made now is the bottom side's, and is listed only there.
    h.state_mut().machining.right_open = true;
    h.state_mut().start_op(crate::cam::toolpath::OpKind::Profile);
    h.state_mut().calculate_op();
    h.state_mut().machining.right = RightMode::List;
    h.run();
    assert_eq!(h.state().work.doc.toolpaths[0].face, 1);
    assert!(h.query_by_label("Toolpaths (Bottom)").is_some());
    h.key_press(egui::Key::Num1);
    h.run();
    assert_eq!(h.state().work.doc.active_face, 0);
    assert!(h.state().work.selection.shapes.is_empty(), "changing side drops the selection");
    assert!(h.query_by_label("Toolpaths (Top)").is_some());
    assert!(!h.state().work.doc.toolpaths.iter().any(|t| h.state().work.doc.side().has_toolpath(t)), "the top side has none");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run();
    assert_eq!(h.state().work.selection.shapes, vec![top]);
    // Turning the block the other way puts the bottom side's shapes half a turn round the middle.
    h.state_mut().change_flip_direction();
    assert!(h.state().work.doc.job.flip_around_y);
    let (lo, hi) = crate::geom::bbox(&h.state().work.doc.vectors.iter().find(|v| v.id == bottom).unwrap().paths).unwrap();
    assert!(((lo[0] + hi[0]) / 2.0 - 7.0).abs() < 1e-6 && ((lo[1] + hi[1]) / 2.0 - 7.0).abs() < 1e-6);
    // One step undoes it.
    h.state_mut().do_undo();
    assert!(!h.state().work.doc.job.flip_around_y);
    let (lo, hi) = crate::geom::bbox(&h.state().work.doc.vectors.iter().find(|v| v.id == bottom).unwrap().paths).unwrap();
    assert!(((lo[0] + hi[0]) / 2.0 - 3.0).abs() < 1e-6, "back where it was");
    // A single-sided job shows everything again.
    h.state_mut().work.doc.job.two_sided = false;
    assert!(h.state().work.doc.vectors.iter().all(|v| h.state().work.doc.sight().shows(v)));
}

/// Copied to the other face, shapes and 3D shapes lie right through the material from where they
/// were, and 3D shapes on one face only make that face's model.
#[test]
fn what_is_copied_to_the_other_face_lies_behind() {
    let mut h = two_components();
    h.state_mut().work.doc.job.two_sided = true;
    h.state_mut().work.doc.job.flip_around_y = true;
    let id = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::circle([2.0, 3.0], 1.0))], Prim::Free);
    h.state_mut().work.selection.shapes = vec![id];
    h.state_mut().copy_to_other_face();
    let copy = h.state().work.doc.vectors.last().unwrap();
    let (lo, hi) = crate::geom::bbox(&copy.paths).unwrap();
    assert_eq!((copy.face, copy.id == id), (1, false));
    assert!(((lo[0] + hi[0]) / 2.0 - 8.0).abs() < 1e-6 && ((lo[1] + hi[1]) / 2.0 - 3.0).abs() < 1e-6);
    let at = |h: &mut Harness<'static, App>, x: f64| {
        h.state_mut().refresh_model();
        h.state().work.model.as_ref().unwrap().sample(x, 5.0)
    };
    // Block 1 stands at 7: its copy at 3 underneath, where block 0 is too, being on both.
    h.state_mut().copy_component_to_other_face(1);
    assert!((at(&mut h, 3.0) - 0.2).abs() < 1e-3 && (at(&mut h, 7.0) - 0.3).abs() < 1e-3);
    h.state_mut().set_active_face(1);
    assert!((at(&mut h, 3.0) - 0.5).abs() < 1e-3 && at(&mut h, 7.0) == 0.0);
    h.state_mut().put_component_on_face(0, true);
    h.state_mut().set_active_face(0);
    assert!(at(&mut h, 3.0) == 0.0 && (at(&mut h, 7.0) - 0.3).abs() < 1e-3);
    // A 3D shape with heights of its own is turned over the same way.
    let a = h.state_mut();
    a.work.selection.component = Some(1);
    a.bake_component();
    a.copy_component_to_other_face(1);
    a.work.doc.components[2].visible = false;
    a.set_active_face(1);
    assert!((at(&mut h, 3.0) - 0.5).abs() < 1e-3 && at(&mut h, 7.0) == 0.0);
    // A one-sided job has them all.
    h.state_mut().work.doc.job.two_sided = false;
    h.state_mut().work.model_dirty = true;
    assert!((at(&mut h, 7.0) - 0.3).abs() < 1e-3);
}

/// Preview All Sides: the bottom side's toolpaths cut their side of the same block, turned over
/// the way the job flips, and where the two sides' cuts meet the material is gone.
#[test]
fn both_sides_preview_as_one_block() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().work.doc.job.two_sided = true;
    h.state_mut().machining.right_open = true;
    let t = h.state().work.doc.job.thickness;
    // A slot 0.3 deep from the top along y = 3, and one 0.3 deep from underneath at the same spot
    // (around X, y on the bottom is H - y).
    let slot = |y: f64| -> Vec<Move> {
        let mut m = vec![Move { p: [1.0, y, 0.5], rapid: true, join: false }];
        m.push(Move { p: [1.0, y, -0.3], rapid: false, join: false });
        m.push(Move { p: [9.0, y, -0.3], rapid: false, join: false });
        m.push(Move { p: [9.0, y, 0.5], rapid: true, join: false });
        m
    };
    let mut op =
        crate::cam::toolpath::blank_op(OpKind::Profile, "p".into(), crate::cam::toolpath::default_tools()[0].clone(), 0.5, Vec::new());
    op.tool.dia = 0.5;
    for (face, y) in [(0u8, 3.0), (1u8, 10.0 - 3.0)] {
        let moves = std::sync::Arc::new(slot(y));
        h.state_mut().work.doc.toolpaths.push(crate::project::Toolpath {
            group: None,
            op: op.clone(),
            visible: true,
            color: [0, 0, 0],
            moves,
            kept_moves: None,
            kept_steps: None,
            face,
            sheet: 0,
        });
    }
    // A bottom-only slot elsewhere, which doesn't meet anything from the top.
    h.state_mut().work.doc.toolpaths.push(crate::project::Toolpath {
        group: None,
        op: op.clone(),
        visible: true,
        color: [0, 0, 0],
        moves: std::sync::Arc::new(slot(10.0 - 7.0)),
        kept_moves: None,
        kept_steps: None,
        face: 1,
        sheet: 0,
    });
    assert!(t < 0.6 + 1e-9, "0.3 from each side reaches through {t}");
    h.state_mut().preview_all_sides();
    h.state_mut().finish_preview();
    let sim = h.state().model3d.view.carve.sim.clone().unwrap();
    let at = |x: f64, y: f64| {
        let g = &sim.grid;
        sim.is_through((x / g.cell).round() as usize, (y / g.cell).round() as usize)
    };
    assert!(at(5.0, 3.0), "the two slots meet: through");
    assert!(!at(5.0, 7.0), "the bottom slot alone stays hidden underneath");
    assert!(!at(5.0, 5.0), "uncut");
    // Previewing one side again starts afresh, without the other side.
    h.state_mut().model3d.view.carve.floor = None;
    h.state_mut().model3d.view.carve.sim = None;
    h.state_mut().preview(vec![0]);
    h.state_mut().finish_preview();
    let sim = h.state().model3d.view.carve.sim.clone().unwrap();
    let g = &sim.grid;
    assert!(!sim.is_through((5.0 / g.cell).round() as usize, (3.0 / g.cell).round() as usize));
}

/// With the bottom side active, Preview All Sides carves the bottom as the side looked at, and the
/// top side's cuts meet it from the other side, the active side first.
#[test]
fn both_sides_preview_from_the_active_side() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().work.doc.job.two_sided = true;
    let slot = |y: f64| -> std::sync::Arc<Vec<Move>> {
        std::sync::Arc::new(vec![
            Move { p: [1.0, y, 0.5], rapid: true, join: false },
            Move { p: [1.0, y, -0.3], rapid: false, join: false },
            Move { p: [9.0, y, -0.3], rapid: false, join: false },
            Move { p: [9.0, y, 0.5], rapid: true, join: false },
        ])
    };
    let mut op =
        crate::cam::toolpath::blank_op(OpKind::Profile, "p".into(), crate::cam::toolpath::default_tools()[0].clone(), 0.5, Vec::new());
    op.tool.dia = 0.5;
    // From the top at y = 3 (on the bottom that's y = 7), and a top-only slot at y = 8.
    for (face, y) in [(0u8, 3.0), (1u8, 7.0), (0u8, 8.0)] {
        h.state_mut().work.doc.toolpaths.push(crate::project::Toolpath {
            group: None,
            op: op.clone(),
            visible: false,
            color: [0, 0, 0],
            moves: slot(y),
            kept_moves: None,
            kept_steps: None,
            face,
            sheet: 0,
        });
    }
    h.state_mut().set_active_face(1);
    h.state_mut().preview_all_sides();
    h.state_mut().finish_preview();
    let sim = h.state().model3d.view.carve.sim.clone().unwrap();
    let at = |x: f64, y: f64| sim.is_through((x / sim.grid.cell).round() as usize, (y / sim.grid.cell).round() as usize);
    assert!(at(5.0, 7.0), "seen from the bottom, the slots meet at its y = 7");
    assert!(!at(5.0, 2.0), "the top-only slot (bottom y = 2) doesn't go through");
    assert_eq!(h.state().work.doc.active_face, 1, "the active side stays active");
}

/// The stock panel, Burin's own layout: pills choose the faces and the units, and the height zero
/// is clicked on the board's front edge; the sizes are written on the picture of the board.
#[test]
fn the_stock_panel_sets_faces_units_and_height_zero_from_its_picture() {
    let mut h = job_with_square([5.0, 5.0]);
    click(&mut h, "Stock & origin...");
    h.run();
    click(&mut h, "Two faces");
    assert!(h.state().work.doc.job.two_sided);
    click(&mut h, "Z zero on the machine bed");
    assert!(h.state().work.doc.job.z_on_bed);
    click(&mut h, "Z zero on the material surface");
    assert!(!h.state().work.doc.job.z_on_bed);
    click(&mut h, "mm");
    assert_eq!(h.state().work.doc.job.units, Units::Mm);
    click(&mut h, "Datum TopRight");
    assert_eq!(h.state().work.doc.job.datum, Datum::TopRight);
    click(&mut h, "OK");
    assert!(matches!(h.state().drawing.in_hand.form, LeftForm::None));
}

#[test]
fn swapping_the_faces_puts_each_sides_shapes_and_toolpaths_on_the_other() {
    let mut h = square_with_profile();
    h.state_mut().work.doc.job.two_sided = true;
    h.run();
    assert_eq!((h.state().work.doc.vectors[0].face, h.state().work.doc.toolpaths[0].face), (0, 0));
    click(&mut h, "Edit");
    click(&mut h, "Swap the two faces");
    assert_eq!((h.state().work.doc.vectors[0].face, h.state().work.doc.toolpaths[0].face), (1, 1));
    click(&mut h, "Undo");
    assert_eq!((h.state().work.doc.vectors[0].face, h.state().work.doc.toolpaths[0].face), (0, 0));
}
