//! The forms that change or copy shapes: move, mirror, distort, offset, copies, tracing a picture.

use super::*;

#[test]
fn transform_forms_open_from_the_panel_and_apply() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let id = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([3.0, 3.0], 2.0, 2.0, 0.0))], Prim::Free);
    h.state_mut().work.selection.shapes = vec![id];
    h.run();
    for label in [
        "Move",
        "Set size",
        "Rotate",
        "Mirror",
        "Alignment tools",
        "Offset",
        "Array copy",
        "Circular copy",
        "Copy along vectors",
        "Nest parts",
        "Join vectors",
        "Create fillets",
        "Trim lines",
        "Vector validator",
        "Dimensions",
        "Text on a curve",
    ] {
        click(&mut h, label);
        assert!(matches!(h.state().drawing.in_hand.form, LeftForm::Xform(_)), "{label}");
        h.get_all_by_label("Close").next().unwrap().click();
        h.run();
        assert!(matches!(h.state().drawing.in_hand.form, LeftForm::None), "{label} closes");
    }
    click(&mut h, "Mirror");
    click(&mut h, "Right");
    let (lo, _) = h.state().work.selected_bbox().unwrap();
    assert!((lo[0] - 4.0).abs() < 1e-9, "mirrored across the right edge: {lo:?}");
}

#[test]
fn the_trace_form_walks_from_nothing_to_vectors() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    click(&mut h, "Trace bitmap");
    assert!(matches!(h.state().drawing.in_hand.form, LeftForm::Trace(_)));
    h.get_by_label("Import a picture to fit vectors to.");
    let (w, size) = (60usize, 60usize);
    let mut rgba = vec![255u8; w * size * 4];
    for y in 15..45 {
        for x in 15..45 {
            let i = (y * w + x) * 4;
            rgba[i..i + 3].copy_from_slice(&[0, 0, 0]);
        }
    }
    h.state_mut().place_bitmap(
        "square".into(),
        "square".into(),
        crate::project::pictures::Image { w, h: size, rgba: std::sync::Arc::new(rgba) },
    );
    h.run();
    click(&mut h, "Preview");
    assert_eq!(h.state().drawing.pictures.trace_preview.len(), 1);
    assert!(h.state().work.doc.vectors.is_empty(), "a preview draws nothing yet");
    click(&mut h, "Apply");
    assert_eq!(h.state().work.doc.vectors.len(), 1);
    assert!(h.state().work.doc.vectors[0].paths[0].closed);
    h.get_all_by_label("Close").next().unwrap().click();
    h.run();
    assert!(matches!(h.state().drawing.in_hand.form, LeftForm::None));
    assert!(h.state().drawing.pictures.trace_preview.is_empty());
}

#[test]
fn dragging_a_distort_corner_reshapes_the_object() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let id = h.state_mut().work.doc.add_vector(vec![crate::geom::Path::closed(crate::geom::rect([5.0, 5.0], 4.0, 4.0, 0.0))], Prim::Free);
    h.state_mut().work.selection.shapes = vec![id];
    h.run();
    click(&mut h, "Distort object");
    h.get_by_label("Selected vectors are valid.");
    click(&mut h, "Apply");
    assert!(h.state().drawing.distort.envelope.is_some());
    let (from, to) = (h.state().drawing.view2d.camera.to_screen([7.0, 7.0]), h.state().drawing.view2d.camera.to_screen([9.0, 8.0]));
    drag(&mut h, from, to);
    let (_, hi) = crate::geom::bbox(&h.state().work.doc.vectors[0].paths).unwrap();
    assert!((hi[0] - 9.0).abs() < 0.05 && (hi[1] - 8.0).abs() < 0.05, "{hi:?}");
    click(&mut h, "Bake Distortion");
    assert!(h.state().drawing.distort.envelope.is_none());
    let (_, still) = crate::geom::bbox(&h.state().work.doc.vectors[0].paths).unwrap();
    assert!((still[0] - 9.0).abs() < 0.05, "the new form stays");
}

#[test]
fn positions_are_shown_and_typed_from_the_chosen_origin() {
    let mut h = job_with_square([8.0, 8.0]);
    h.state_mut().work.doc.job.datum = Datum::Centre;
    h.run();
    click(&mut h, "Move");
    // The square is at 8,8 on the sheet: 3,3 from the middle of a 10 wide job.
    assert!(h.get_all_by_value("3.0").count() >= 2, "both fields show 3");
    let LeftForm::Xform(f) = &h.state().drawing.in_hand.form else { panic!("the move form is open") };
    assert_eq!((f.dx, f.dy), (8.0, 8.0), "it is still kept as a place on the sheet");
    h.get_all_by_value("3.0").next().unwrap().focus();
    h.run();
    h.get_all_by_value("3.0").next().unwrap().type_text("1");
    h.run();
    let LeftForm::Xform(f) = &h.state().drawing.in_hand.form else { panic!("the move form is open") };
    // A box reached is all chosen, so "1" replaced "3.0": 1 from the origin, which is 6 on the sheet.
    assert!((f.dx - 6.0).abs() < 1e-9, "typed value counts from the origin: {}", f.dx);
    assert_eq!(f.dy, 8.0);
}

/// The middles of the sides can hold a shape too: Set Size grows from the middle of the left side.
#[test]
fn the_middles_of_the_sides_are_anchors_too() {
    assert_eq!(Datum::Left.of_box([0.0, 0.0], [4.0, 2.0]), [0.0, 1.0]);
    assert_eq!(Datum::Top.of_box([0.0, 0.0], [4.0, 2.0]), [2.0, 2.0]);
    assert_eq!(Datum::Right.of_box([0.0, 0.0], [4.0, 2.0]), [4.0, 1.0]);
    assert_eq!(Datum::Bottom.of_box([0.0, 0.0], [4.0, 2.0]), [2.0, 0.0]);
    let mut h = job_with_square([5.0, 5.0]);
    click(&mut h, "Move");
    h.get_by_label("Anchor Left").click();
    h.run();
    let LeftForm::Xform(f) = &h.state().drawing.in_hand.form else { panic!("the move form is open") };
    assert_eq!(f.anchor, Datum::Left);
}

/// The person's report: an offset can take seconds in the browser. Apply first says it is working
/// it out, in the form and over the drawing, then makes the new outline.
#[test]
fn an_offset_says_it_is_working_before_it_runs() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().start_xform(crate::ui::app::Xform::Offset);
    h.run();
    let before = h.state().work.doc.vectors.len();
    h.get_by_label("Apply").click();
    h.step();
    h.step();
    assert!(h.state().shape_forms.busy_apply.is_some(), "working on it, not yet done");
    assert_eq!(h.state().work.doc.vectors.len(), before);
    h.get_all_by_label("Working it out...").next().expect("it says so");
    for _ in 0..5 {
        h.step();
    }
    assert!(h.state().shape_forms.busy_apply.is_none());
    assert_eq!(h.state().work.doc.vectors.len(), before + 1, "the outline is made");
}

/// The person's report: 3 columns and 1 line put a copy on a second line. The grid holds the shapes
/// copied in its first place: 3 by 1 is them and two copies, all on one line.
#[test]
fn columns_and_lines_count_the_shapes_copied_too() {
    let mut h = job_with_square([5.0, 5.0]);
    let id = h.state().work.doc.vectors[0].id();
    h.state_mut().work.selection.shapes = vec![id];
    h.state_mut().open_var_copy();
    {
        let f = h.state_mut().shape_windows.var_copy.as_mut().unwrap();
        (f.copies.cols, f.copies.rows, f.copies.dx, f.copies.dy, f.copies.use_offset) = (3, 1, 10.0, 10.0, true);
    }
    h.run();
    h.get_by_label_contains("2 copies");
    click(&mut h, "Make the copies");
    let ys: Vec<f64> = h.state().work.doc.vectors.iter().map(|v| crate::geom::bbox(&v.paths).unwrap().0[1]).collect();
    assert_eq!(h.state().work.doc.vectors.len(), 3);
    assert!(ys.iter().all(|y| (y - ys[0]).abs() < 1e-9), "all on one line: {ys:?}");
    // 2 by 2: the square and three copies, two lines.
    h.state_mut().work.selection.shapes = vec![id];
    h.state_mut().open_var_copy();
    {
        let f = h.state_mut().shape_windows.var_copy.as_mut().unwrap();
        (f.copies.cols, f.copies.rows, f.copies.dx, f.copies.dy, f.copies.use_offset) = (2, 2, 10.0, 10.0, true);
    }
    h.run();
    click(&mut h, "Make the copies");
    assert_eq!(h.state().work.doc.vectors.len(), 6);
    // The spacing as the space left between copies: the next starts that far past the last's edge.
    let (lo, hi) = crate::geom::bbox(&h.state().work.doc.vectors.iter().find(|v| v.id() == id).unwrap().paths).unwrap();
    h.state_mut().work.selection.shapes = vec![id];
    h.state_mut().open_var_copy();
    {
        let f = h.state_mut().shape_windows.var_copy.as_mut().unwrap();
        (f.copies.cols, f.copies.rows, f.copies.dx, f.copies.dy, f.copies.use_offset) = (2, 1, 3.0, 3.0, false);
    }
    h.run();
    click(&mut h, "Make the copies");
    let last = h.state().work.doc.vectors.last().unwrap();
    let (clo, _) = crate::geom::bbox(&last.paths).unwrap();
    assert!((clo[0] - (hi[0] + 3.0)).abs() < 1e-9, "{clo:?} after {hi:?}");
    let _ = lo;
}
