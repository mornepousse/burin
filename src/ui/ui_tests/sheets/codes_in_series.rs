//! Codes copied with variables and laid out on plates, each with its own text, then read back.

use super::*;
use crate::codes::{Code, CodeKind, CodeShapes, Picture};
use crate::geom;
use crate::project::series::plates::Fill;
use crate::project::{Doc, Vector};
use crate::ui::drawing::varcopy::VarCopyForm;

/// A millimetre job with a code on it, chosen, and the variable `a` at 1.
fn job_with(kind: CodeKind, text: &str) -> App {
    let mut a = new_job();
    a.work.doc.job.units = crate::project::Units::Mm;
    a.work.doc.job.set_width(600.0);
    a.work.doc.job.set_height(400.0);
    a.set_variables(vec![crate::formula::Variable { name: "a".into(), value: 1.0 }]).unwrap();
    let prim = Prim::Code { at: [10.0, 10.0], code: Code::new(kind, text, 30.0) };
    let id = a.work.doc.add_vector(prim.paths(), prim);
    a.work.selection.shapes = vec![id];
    a
}

/// The copy window's values: three across, the variable stepping by one, and this data.
fn form(a: &mut App, data: &str) -> VarCopyForm {
    a.open_var_copy();
    let mut f = a.shape_windows.var_copy.take().expect("the window opens");
    (f.copies.rows, f.copies.cols, f.copies.dx, f.copies.dy, f.copies.use_offset) = (1, 3, 50.0, 0.0, true);
    f.copies.steps = vec![("a".into(), 1.0)];
    f.copies.data = data.into();
    f
}

fn codes(a: &App) -> Vec<&Vector> {
    a.work.doc.vectors.iter().filter(|v| v.prim().code().is_some()).collect()
}

/// What a QR code reader reads in the lines of a shape, whatever the shape says it is.
fn read(v: &Vector) -> Option<String> {
    let (lo, hi) = geom::bbox(&v.paths)?;
    let rim = (hi[0] - lo[0]) / 5.0;
    let mut paths = v.paths.clone();
    for p in paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
        *p = [p[0] - lo[0] + rim, p[1] - lo[1] + rim];
    }
    let (width, height) = (hi[0] - lo[0] + 2.0 * rim, hi[1] - lo[1] + 2.0 * rim);
    let picture = Picture::of_outlines(&CodeShapes { paths, width, height, module: 1.0, narrowest: 1.0 }, 400.0 / width);
    let shade = |x: usize, y: usize| if picture.is_dark(x, y) { 0 } else { 255 };
    let mut image = rqrr::PreparedImage::prepare_from_greyscale(picture.wide(), picture.tall(), shade);
    image.detect_grids().first()?.decode().ok().map(|(_, text)| text)
}

fn width(v: &Vector) -> f64 {
    geom::bbox(&v.paths).map_or(0.0, |(lo, hi)| hi[0] - lo[0])
}

#[test]
fn numbered_codes_read_back() {
    let mut a = job_with(CodeKind::Qr, "A-{a:4}");
    let f = form(&mut a, "");
    assert_eq!(a.make_var_copies(&f), Ok(2));
    let read: Vec<String> = codes(&a).into_iter().filter_map(read).collect();
    assert_eq!(read, ["A-{a:4}", "A-0002", "A-0003"], "the original stays as it is");
    a.do_undo();
    assert_eq!(codes(&a).len(), 1);
}

#[test]
fn codes_filled_from_a_spreadsheet_read_back() {
    let mut a = job_with(CodeKind::Qr, "##name##: ##job##");
    let f = form(&mut a, "name,job\n\"Durand, Paul\",\"dit \"\"Polo\"\"\"\nÉloïse,tourneuse\n");
    a.make_var_copies(&f).unwrap();
    let read: Vec<String> = codes(&a)[1..].iter().filter_map(|v| read(v)).collect();
    assert_eq!(read, ["Durand, Paul: dit \"Polo\"", "Éloïse: tourneuse"]);
}

/// Saved, opened again, resized, taken back, turned in a group, copied, on plates: still read.
#[test]
fn a_code_reads_back_after_all_that() {
    let mut a = job_with(CodeKind::Qr, "https://example.org/{a:3}");
    a.work.map_selected(|p| [p[0] * 1.5, p[1] * 1.5]);
    a.work.checkpoint();
    a.work.map_selected(|p| [p[0] * 4.0, p[1]]);
    a.do_undo();
    a.work.doc = Doc::from_text(&a.work.doc.to_text().unwrap()).unwrap();
    a.turn_selected(90.0);
    let frame = Prim::Rect { c: [40.0, 40.0], w: 80.0, h: 80.0, corner: 0.0 };
    let frame = a.work.doc.add_vector(frame.paths(), frame);
    a.work.selection.shapes = vec![a.work.doc.vectors[0].id(), frame];
    a.group_selected();
    let mut f = form(&mut a, "");
    f.copies.dx = 100.0;
    a.make_var_copies(&f).unwrap();
    a.work.doc = Doc::from_text(&a.work.doc.to_text().unwrap()).unwrap();
    let read = |a: &App| -> Vec<String> {
        let groups = a.work.doc.vectors.iter().filter_map(|v| v.members_now());
        groups.flatten().filter(|m| m.prim().code().is_some()).filter_map(|m| read(&m)).collect()
    };
    assert_eq!(read(&a), ["https://example.org/{a:3}", "https://example.org/002", "https://example.org/003"]);

    // Then the last of them, on plates.
    let last = a.work.doc.vectors.pop().unwrap();
    a.work.doc.vectors = vec![last].into();
    a.work.selection.shapes = vec![a.work.doc.vectors[0].id()];
    a.open_plates();
    let mut f = a.shape_windows.plates.take().unwrap();
    f.plates.data = "\"one, two\"\nthree\n".into();
    (f.plates.across, f.plates.down, f.plates.auto_count) = (2, 1, false);
    f.plates.texts[0].2 = Fill::Column(0);
    a.make_plates(&f).unwrap();
    assert_eq!(read(&a), ["one, two", "three"]);
}

/// One bad line, and nothing is copied: the line is named.
#[test]
fn a_text_that_is_no_code_stops_the_whole_run() {
    let mut a = job_with(CodeKind::Ean13, "##n##");
    let f = form(&mut a, "n\n4006381333931\n4006381333932\n9780306406157\n");
    let why = a.make_var_copies(&f).unwrap_err();
    assert!(why.contains("Line 3") && why.contains("4006381333932"), "{why}");
    assert_eq!(a.work.doc.vectors.len(), 1);

    a.work.doc.vectors[0].set_words("4006381333931".into());
    a.open_plates();
    let mut f = a.shape_windows.plates.take().unwrap();
    f.plates.texts[0].2 = Fill::Column(0);
    f.plates.data = "4006381333931\n12\n".into();
    let why = a.make_plates(&f).unwrap_err();
    assert!(why.contains("Line 2"), "{why}");
    assert_eq!((a.work.doc.vectors.len(), a.work.doc.vectors[0].words()), (1, Some("4006381333931")));
    f.plates.data.clear();
    f.plates.texts[0].2 = Fill::Counter { start: 1.0, step: 1.0, digits: 3, decimals: 0 };
    assert!(a.make_plates(&f).unwrap_err().contains("Plate 1"));
}

#[test]
fn the_codes_of_a_run_are_all_of_a_size() {
    for (same_size, kind) in [(true, CodeKind::Qr), (false, CodeKind::Qr), (true, CodeKind::DataMatrix)] {
        let mut a = job_with(kind, "##t##");
        let prim = a.work.doc.vectors[0].prim().code().unwrap().clone();
        let by_square = crate::codes::CodeLook { size: crate::codes::CodeSize::Module(1.0), ..prim.look };
        a.work.doc.vectors[0].change_code(&|code| code.look = by_square);
        let long = "a longer text, for which more squares are needed";
        let mut f = form(&mut a, &format!("t\nshort\n\"{long}\"\n"));
        f.copies.same_size = same_size;
        a.make_var_copies(&f).unwrap();
        let made = &codes(&a)[1..];
        assert_eq!((width(made[0]) - width(made[1])).abs() < 1e-9, same_size, "{kind:?}");
        if kind == CodeKind::Qr {
            assert_eq!((read(made[0]).as_deref(), read(made[1]).as_deref()), (Some("short"), Some(long)));
        }
    }
}

/// Asked for, the shapes copied take the first values, so that no mark is left to be cut.
#[test]
fn the_original_is_filled_in_when_asked() {
    let mut a = job_with(CodeKind::Qr, "A-{a:4}");
    let mut f = form(&mut a, "");
    f.copies.fill_original = true;
    a.make_var_copies(&f).unwrap();
    let said = |a: &App| codes(a).into_iter().filter_map(read).collect::<Vec<String>>();
    assert_eq!(said(&a), ["A-0001", "A-0002", "A-0003"]);
    a.do_undo();
    assert_eq!(said(&a), ["A-{a:4}"]);

    let mut a = job_with(CodeKind::Qr, "##t##");
    let mut f = form(&mut a, "t\none\ntwo\nthree\n");
    f.copies.fill_original = true;
    assert_eq!(a.make_var_copies(&f), Ok(2));
    assert_eq!(said(&a), ["one", "two", "three"]);
    // A single line fills in the original alone.
    let mut a = job_with(CodeKind::Qr, "##t##");
    let mut f = form(&mut a, "t\none\n");
    f.copies.fill_original = true;
    assert_eq!(a.make_var_copies(&f), Ok(0));
    assert_eq!(said(&a), ["one"]);
}

/// The window shows what the first and the last will say.
#[test]
fn the_window_shows_the_first_and_the_last() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    h.state_mut().work.doc = job_with(CodeKind::Qr, "A-{a:4}").work.doc;
    let id = h.state().work.doc.vectors[0].id();
    h.state_mut().work.selection.shapes = vec![id];
    let mut f = form(h.state_mut(), "");
    f.copies.cols = 5;
    h.state_mut().shape_windows.var_copy = Some(f);
    h.run();
    assert!(h.query_by_label("“A-0002” … “A-0005”").is_some());
    assert!(h.query_by_label("All the codes the same size").is_some());
    click(&mut h, "Fill in the original too");
    assert!(h.query_by_label("“A-0001” … “A-0005”").is_some());
}
