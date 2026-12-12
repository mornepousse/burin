//! Text: on a line, on a curve, fitted, turned into curves, spelled.

use super::*;

/// A text set in the middle of a flat line, chosen: the job, the text and the line.
fn text_on_a_line() -> (Harness<'static, App>, u64, u64) {
    let text = Prim::Text { at: [1.0, 1.0], height: 0.5, text: "AB".into(), style: Default::default() };
    let (mut h, id) = job_with_shape(text);
    let a = h.state_mut();
    (a.drawing.view2d.snap, a.drawing.view2d.snap_shapes) = (false, false);
    let line = a.work.doc.add_vector(vec![crate::geom::Path::open(vec![[2.0, 6.0], [10.0, 6.0]])], Prim::Free);
    a.work.selection.shapes = vec![id, line];
    a.start_xform(Xform::TextOnCurve);
    if let LeftForm::Xform(f) = &mut a.drawing.in_hand.form {
        (f.anchor, f.distance) = (Datum::Centre, 0.0);
    }
    a.apply_xform();
    h.run();
    assert_eq!(h.state().work.selection.shapes, vec![id], "ready to be changed");
    (h, id, line)
}

fn middle_of(h: &Harness<'static, App>, id: u64) -> [f64; 2] {
    let (lo, hi) = box_of(h, id);
    [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0]
}

#[test]
fn single_line_text_is_engraved_along_its_lines() {
    let mut h = job_with_square([8.0, 8.0]);
    let style = crate::fonts::TextStyle { font: "Single Line Sans".into(), ..Default::default() };
    let prim = Prim::Text { at: [1.0, 1.0], height: 1.0, text: "HI".into(), style };
    let id = h.state_mut().work.doc.add_vector(prim.paths(), prim);
    assert!(h.state().work.doc.vectors.iter().find(|v| v.id() == id).unwrap().paths.iter().all(|p| !p.closed));
    h.state_mut().work.selection.shapes = vec![id];
    h.state_mut().start_op(crate::cam::toolpath::OpKind::Engrave);
    h.state_mut().calculate_op();
    h.run();
    let tp = h.state().work.doc.toolpaths.last().expect("a toolpath");
    let cuts = tp.moves().iter().filter(|m| !m.rapid).count();
    assert!(cuts > 6, "the tool follows the strokes: {cuts} cuts");
    // Saved and read back, the text keeps its font.
    let text = serde_json::to_string(&h.state().work.doc).unwrap();
    assert!(text.contains("Single Line Sans"));
    let back: crate::project::Doc = serde_json::from_str(&text).unwrap();
    assert!(back.vectors.iter().any(|v| matches!(v.prim(), Prim::Text { style, .. } if style.font == "Single Line Sans")));
}

#[test]
fn a_text_is_fitted_into_the_selected_shape() {
    let mut h = job_with_square([5.0, 5.0]);
    h.state_mut().start_draw(crate::project::DrawKind::Text);
    h.run();
    assert!(h.query_by_label("Fit to Selected Shape").is_some());
    h.get_by_label("Fit to Selected Shape").click();
    h.run();
    let LeftForm::Draw(f) = &h.state().drawing.in_hand.form else { panic!("the text form is open") };
    let paths = crate::fonts::text_paths(&f.text, f.text_height, f.c, &f.text_style);
    let (lo, hi) = crate::geom::bbox(paths.iter()).unwrap();
    // The square is 2 wide round 5,5: the text fills it across and sits in its middle.
    assert!((hi[0] - lo[0] - 2.0).abs() < 1e-6, "{lo:?} {hi:?}");
    assert!(((lo[1] + hi[1]) / 2.0 - 5.0).abs() < 1e-6);
}

/// With a text chosen, a click between two of its letters brings them closer, and Shift moves
/// them apart.
#[test]
fn a_click_between_letters_moves_them() {
    let mut h = job_with_square([5.0, 5.0]);
    let prim = Prim::Text { at: [2.0, 5.0], height: 1.0, text: "WAV".into(), style: crate::fonts::TextStyle::default() };
    let id = h.state_mut().work.doc.add_vector(prim.paths(), prim);
    h.state_mut().work.selection.shapes = vec![id];
    h.run();
    let carets = crate::fonts::letter_carets("WAV", 1.0, [2.0, 5.0], &crate::fonts::TextStyle::default());
    let a = carets[1];
    let gap = h.state().drawing.view2d.camera.to_screen([a.x, a.base + 0.5]);
    assert!(h.state().text_gap_under(gap).is_some());
    click_at(&mut h, gap);
    let gaps = |h: &Harness<'static, App>| match &h.state().work.doc.vectors.iter().find(|v| v.id() == id).unwrap().prim() {
        Prim::Text { style, .. } => style.letter_gaps.clone(),
        _ => Vec::new(),
    };
    assert!(gaps(&h).get(1).is_some_and(|g| *g < 0.0), "closer: {:?}", gaps(&h));
    assert_eq!(h.state().work.selection.shapes, vec![id], "the text stays chosen");
    h.state_mut().do_undo();
    assert!(gaps(&h).is_empty(), "one undo step");
    // Alt: every letter of the line, by the same.
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::ALT));
    click_at(&mut h, gap);
    let all = gaps(&h);
    assert!(all.len() == 3 && all[0] == 0.0 && all[1] < 0.0 && (all[1] - all[2]).abs() < 1e-9, "{all:?}");
}

/// The fonts chosen lately come first in the list.
#[test]
fn the_last_fonts_chosen_head_the_list() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    click(&mut h, "Draw text");
    h.state_mut().shape_forms.open_font_list = Some("Script".into());
    h.run();
    assert!(h.query_by_label("Recently used").is_none());
    click(&mut h, "Script (single line)");
    h.state_mut().shape_forms.open_font_list = Some("Script".into());
    h.run();
    h.get_by_label("Recently used");
    assert_eq!(h.get_all_by_label("Script (single line)").count(), 2, "among the last ones, and in its place");
}

/// The list of fonts shows only the single-line ones when asked, and a click on one takes it and
/// shuts the list.
#[test]
fn the_font_list_can_show_only_the_single_line_fonts() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    click(&mut h, "Draw text");
    h.state_mut().shape_forms.open_font_list = Some(String::new());
    h.run();
    let in_list = |h: &Harness<'static, App>| h.query_all_by_label("Burin (built in)").count();
    let with_all = in_list(&h);
    click(&mut h, "Single line");
    assert_eq!(in_list(&h), with_all - 1, "the list stays open, without Burin's own font");
    h.get_by_label("Single line: Gothic");
    click(&mut h, "Relief (single line)");
    let LeftForm::Draw(f) = &h.state().drawing.in_hand.form else { panic!("the text form is open") };
    assert_eq!(f.text_style.font, "Single Line Relief");
    assert!(h.query_by_label("Single line: Gothic").is_none(), "the list is shut");
    // It has no bold: the button is grey.
    assert!(h.get_by_label("Bold").accesskit_node().is_disabled());
}

/// The tool follows the lines of a joined hand with accents, at the size asked.
#[test]
fn a_script_with_accents_is_engraved() {
    let mut h = job_with_square([8.0, 8.0]);
    let style = crate::fonts::TextStyle { font: "Single Line Allure".into(), ..Default::default() };
    let prim = Prim::Text { at: [1.0, 1.0], height: 1.0, text: "Héçœ".into(), style };
    let id = h.state_mut().work.doc.add_vector(prim.paths(), prim);
    let (lo, hi) = box_of(&h, id);
    h.state_mut().work.selection.shapes = vec![id];
    h.state_mut().start_op(crate::cam::toolpath::OpKind::Engrave);
    h.state_mut().calculate_op();
    h.run();
    let tp = h.state().work.doc.toolpaths.last().expect("a toolpath");
    let across = tp.moves().iter().filter(|m| !m.rapid).map(|m| m.p[0]).fold((f64::MAX, f64::MIN), |(l, r), x| (l.min(x), r.max(x)));
    assert!((across.0 - lo[0]).abs() < 0.01 && (across.1 - hi[0]).abs() < 0.01, "from end to end: {across:?} {lo:?} {hi:?}");
}

/// The person's request: Convert Text to Curves. Each letter becomes a shape of its own with its
/// holes, the letters of the text grouped, and their points can be edited (no longer a text).
#[test]
fn a_text_converts_to_curves_letter_by_letter() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    let a = h.state_mut();
    let prim = Prim::Text { at: [1.0, 1.0], height: 2.0, text: "OB".into(), style: Default::default() };
    let id = a.work.doc.add_vector(prim.paths(), prim);
    let outline = a.work.doc.vectors.iter().find(|v| v.id() == id).unwrap().paths.clone();
    a.work.selection.shapes = vec![id];
    a.text_to_curves();
    h.run();
    let a = h.state();
    assert!(!a.work.doc.vectors.iter().any(|v| matches!(v.prim(), Prim::Text { .. })), "no text left");
    let group = a.work.doc.vectors.iter().find(|v| a.work.selection.shapes.contains(&v.id())).unwrap();
    assert!(group.is_group());
    let mut holes: Vec<usize> = group.members.iter().map(|m| m.paths.len()).collect();
    holes.sort();
    assert_eq!(holes, [2, 3], "O with its hole, B with its two");
    assert_eq!(
        group.paths.iter().map(|p| p.pts.len()).sum::<usize>(),
        outline.iter().map(|p| p.pts.len()).sum::<usize>(),
        "the same outline"
    );
}

#[test]
fn welding_a_text_joins_its_letters_and_keeps_their_insides() {
    let style = crate::fonts::TextStyle { spacing: 0.75, ..Default::default() };
    let (mut h, id) = job_with_shape(Prim::Text { at: [1.0, 4.0], height: 2.0, text: "BOB".into(), style });
    let area = |paths: &[crate::geom::Path]| crate::geom::bbox(paths).unwrap();
    let before = h.state().work.doc.vectors[0].paths.clone();
    assert_eq!(before.len(), 3 + 5, "three letters with five insides");
    click(&mut h, "Weld shapes");
    let after = h.state().work.doc.vectors[0].paths.clone();
    assert_eq!(h.state().work.doc.vectors.len(), 1);
    assert_ne!(h.state().work.doc.vectors[0].id(), id);
    let turned = |sign: f64| after.iter().filter(|p| crate::geom::signed_area(&p.pts) * sign > 0.0).count();
    let (outer, inner) = (turned(1.0).min(turned(-1.0)), turned(1.0).max(turned(-1.0)));
    assert!(outer < 3 && inner >= 5, "{outer} outlines, {inner} insides");
    let ((a, b), (c, d)) = (area(&before), area(&after));
    assert!((a[0] - c[0]).abs() < 1e-3 && (b[0] - d[0]).abs() < 1e-3, "no bigger, no smaller");
    // Its letters as separate shapes in a group weld the same way.
    click(&mut h, "Undo");
    h.state_mut().work.selection.shapes = vec![id];
    h.state_mut().text_to_curves();
    h.run();
    click(&mut h, "Weld shapes");
    assert_eq!(h.state().work.doc.vectors[0].paths.len(), after.len());
}

#[test]
fn a_text_on_a_curve_slides_by_its_handle_and_comes_off() {
    let (mut h, id, _) = text_on_a_line();
    assert!((middle_of(&h, id)[0] - 6.0).abs() < 0.2);
    let (from, to) = (h.state().drawing.view2d.camera.to_screen([6.0, 6.0]), h.state().drawing.view2d.camera.to_screen([8.0, 6.0]));
    drag(&mut h, from, to);
    assert!((middle_of(&h, id)[0] - 8.0).abs() < 0.2, "{:?}", middle_of(&h, id));
    h.run_steps(3);
    assert!((middle_of(&h, id)[0] - 8.0).abs() < 0.2, "the form leaves it there");
    click(&mut h, "Undo");
    h.run_steps(3);
    assert!((middle_of(&h, id)[0] - 6.0).abs() < 0.2, "one step of undo, that the form doesn't do again");
    click(&mut h, "Take the text off the curve");
    let v = h.state().work.doc.vectors.iter().find(|v| v.id() == id).unwrap();
    assert!(matches!(v.prim(), Prim::Text { text, at, .. } if text == "AB" && *at == [1.0, 1.0]) && v.on_curve.is_none());
}

#[test]
fn a_text_follows_its_curve_unless_it_was_changed_on_its_own() {
    let (mut h, id, line) = text_on_a_line();
    let up = |h: &mut Harness<'static, App>, ids: &[u64]| {
        for v in h.state_mut().work.doc.vectors.iter_mut().filter(|v| ids.contains(&v.id())) {
            for p in v.paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
                p[1] += 1.0;
            }
        }
        h.run_steps(2);
    };
    let before = middle_of(&h, id)[1];
    up(&mut h, &[line]);
    assert!((middle_of(&h, id)[1] - before - 1.0).abs() < 1e-6, "it follows");
    up(&mut h, &[line, id]);
    assert!((middle_of(&h, id)[1] - before - 2.0).abs() < 1e-6, "moved together, it isn't moved twice");
    let on = |h: &Harness<'static, App>| h.state().work.doc.vectors.iter().any(|v| v.id() == id && v.on_curve.is_some());
    assert!(on(&h));
    up(&mut h, &[id]);
    up(&mut h, &[id]);
    up(&mut h, &[line]);
    assert!((middle_of(&h, id)[1] - before - 4.0).abs() < 1e-6 && !on(&h), "it stays where it was put");
}

/// A wrong word of a text is listed under it, and put right with a click.
#[test]
fn a_wrong_word_is_put_right() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().start_draw(crate::project::DrawKind::Text);
    let set = |h: &mut Harness<'static, App>, text: &str| {
        if let LeftForm::Draw(f) = &mut h.state_mut().drawing.in_hand.form {
            f.text = text.into();
        }
        h.run();
    };
    set(&mut h, "Le bios sec");
    assert!(h.query_by_label("It is right").is_none(), "no dictionary, nothing said to be wrong");
    let book = crate::spelling::Speller::parse(b"TRY abios", "3\nbois\nle\nsec".as_bytes()).unwrap();
    h.state_mut().shape_windows.spelling.book = Some(("test".into(), Ok(book)));
    h.run();
    click(&mut h, "bois");
    assert!(matches!(&h.state().drawing.in_hand.form, LeftForm::Draw(f) if f.text == "Le bois sec"));
    assert!(h.query_by_label("It is right").is_none());
    // A word that's right all the same is kept.
    set(&mut h, "Le Xylo sec");
    click(&mut h, "It is right");
    h.run();
    assert!(h.query_by_label("It is right").is_none() && h.state().shape_windows.spelling.kept.own == ["Xylo"]);
}
