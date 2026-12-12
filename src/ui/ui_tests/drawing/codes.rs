//! QR codes and bar codes on the sheet: saved, taken back, resized, read.

use super::*;
use crate::codes::{Code, CodeKind, CodeSize};
use crate::geom;
use crate::project::{Doc, DrawKind, Vector};

/// A job with a code on it, chosen.
fn job_with(kind: CodeKind, text: &str) -> App {
    let mut a = new_job();
    let prim = Prim::Code { at: [2.0, 3.0], code: Code::new(kind, text, 4.0) };
    let id = a.work.doc.add_vector(prim.paths(), prim);
    a.work.selection.shapes = vec![id];
    a
}

fn width(v: &Vector) -> f64 {
    geom::bbox(&v.paths).map_or(0.0, |(lo, hi)| hi[0] - lo[0])
}

#[test]
fn a_code_is_saved_and_opened_again() {
    let mut a = job_with(CodeKind::Qr, "A-0007");
    let mark = |a: &App| serde_json::from_str::<serde_json::Value>(&a.work.doc.to_text().unwrap()).unwrap()["format"].clone();
    assert_eq!(mark(&a), 3);
    for done in ["as drawn", "turned", "in a group", "in a group, turned"] {
        match done {
            "turned" => a.turn_selected(30.0),
            "in a group" => {
                let c = Prim::Circle { c: [1.0, 1.0], r: 0.4 };
                let id = a.work.doc.add_vector(c.paths(), c);
                a.work.selection.shapes.push(id);
                a.group_selected();
            }
            "in a group, turned" => a.turn_selected(30.0),
            _ => {}
        }
        assert_eq!(mark(&a), 3, "{done}");
        let opened = Doc::from_text(&a.work.doc.to_text().unwrap()).unwrap();
        let (now, then) = (&opened.vectors[0], &a.work.doc.vectors[0]);
        assert!(geom::same_points(&now.paths, &then.paths, 1e-9), "{done}");
        let mut codes = Vec::new();
        now.each(&mut |m| codes.extend(m.prim().code().cloned()));
        assert_eq!(codes, [Code::new(CodeKind::Qr, "A-0007", 4.0)], "{done}");
    }
    // Older Burins go on opening the projects they can read.
    a.work.doc.vectors.clear();
    assert_eq!(mark(&a), 1);
}

#[test]
fn a_code_is_taken_back_and_put_again() {
    let mut a = new_job();
    a.start_draw(DrawKind::Code);
    if let LeftForm::Draw(f) = &mut a.drawing.in_hand.form {
        f.code = Code::new(CodeKind::Ean13, "4006381333931", 4.0);
    }
    a.apply_draw();
    assert_eq!(a.work.doc.vectors[0].words(), Some("4006381333931"));
    if let LeftForm::Draw(f) = &mut a.drawing.in_hand.form {
        f.code.text = "9780306406157".into();
    }
    a.apply_draw();
    assert_eq!((a.work.doc.vectors.len(), a.work.doc.vectors[0].words()), (1, Some("9780306406157")));
    a.do_undo();
    assert_eq!(a.work.doc.vectors[0].words(), Some("4006381333931"));
    a.do_undo();
    assert!(a.work.doc.vectors.is_empty());
    a.do_redo();
    assert_eq!(a.work.doc.vectors[0].words(), Some("4006381333931"));
    assert_eq!(a.work.doc.vectors[0].paths, a.work.doc.vectors[0].prim().paths());
}

#[test]
fn a_resized_code_keeps_what_it_says() {
    let mut a = job_with(CodeKind::Qr, "A-0007");
    let before = width(&a.work.doc.vectors[0]);
    a.work.map_selected(|p| [p[0] * 2.0, p[1] * 2.0]);
    let v = &a.work.doc.vectors[0];
    assert!((width(v) - before * 2.0).abs() < 1e-9);
    let Prim::Code { code, .. } = v.prim() else { panic!("{:?}", v.prim()) };
    assert_eq!((code.look.size, code.text.as_str()), (CodeSize::Width(8.0), "A-0007"));
    // Wider bars, no taller.
    let mut a = job_with(CodeKind::Code128, "A-0007");
    a.work.map_selected(|p| [p[0] * 2.0, p[1]]);
    let Prim::Code { code, .. } = a.work.doc.vectors[0].prim() else { panic!("{:?}", a.work.doc.vectors[0].prim()) };
    assert_eq!(code.look.size, CodeSize::Width(8.0));
    assert!((code.look.bar_height - 1.6).abs() < 1e-9);
}

/// From the button of the Draw panel: the kind from its list, the text, the code on the sheet.
#[test]
fn a_kind_is_found_in_the_list_and_its_code_drawn() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    click(&mut h, "Draw a QR code or a bar code");
    click(&mut h, "Kind of code: QR code");
    h.state_mut().shape_windows.codes.open_list("marking parts");
    h.run();
    assert!(h.query_by_label("EAN-13").is_none(), "only what was searched for");
    click(&mut h, "Data Matrix");
    assert!(h.query_by_label("Kind of code: Data Matrix").is_some());
    click(&mut h, "Apply");
    let code = h.state().work.doc.vectors[0].prim().code().expect("a code").clone();
    assert_eq!((code.kind, code.text.as_str()), (CodeKind::DataMatrix, CodeKind::DataMatrix.sample()));
    // Its own text stays when the kind changes.
    if let LeftForm::Draw(f) = &mut h.state_mut().drawing.in_hand.form {
        f.code.text = "4006381333931".into();
    }
    h.state_mut().shape_windows.codes.open_list("EAN-13");
    h.run();
    click(&mut h, "EAN-13");
    click(&mut h, "Apply");
    let code = h.state().work.doc.vectors[0].prim().code().expect("a code").clone();
    assert_eq!((code.kind, code.text.as_str()), (CodeKind::Ean13, "4006381333931"));
    assert!(code.look.bar_height > 0.5, "bars of the usual height: {:?}", code.look);
}

#[test]
fn a_text_that_is_no_code_is_refused_with_the_reason() {
    let mut a = new_job();
    a.start_draw(DrawKind::Code);
    if let LeftForm::Draw(f) = &mut a.drawing.in_hand.form {
        f.code = Code::new(CodeKind::Ean13, "12AB", 4.0);
    }
    a.apply_draw();
    assert!(a.work.doc.vectors.is_empty());
    assert!(a.work.notices.status.contains("EAN-13"), "{}", a.work.notices.status);
}

#[test]
fn a_code_is_made_to_fit_the_tool() {
    let mut h = harness();
    crate::ui::states::open_state(h.state_mut(), "code");
    h.run();
    click(&mut h, "Make it fit the tool");
    click(&mut h, "Apply");
    let code = h.state().work.doc.vectors[0].prim().code().unwrap().clone();
    let shapes = code.shapes().unwrap();
    assert!(shapes.lets_through(3.175) && !shapes.lets_through(3.5), "{}", shapes.narrowest);
}

#[test]
fn a_code_is_drawn_as_wide_as_dragged() {
    let mut h = harness();
    click(&mut h, "Start a new project");
    click(&mut h, "OK");
    click(&mut h, "Draw a QR code or a bar code");
    let (from, to) = {
        let a = h.state();
        (a.drawing.view2d.camera.to_screen([2.0, 2.0]), a.drawing.view2d.camera.to_screen([5.0, 5.0]))
    };
    drag(&mut h, from, to);
    let Prim::Code { at, code } = &h.state().work.doc.vectors[0].prim() else { panic!("a code") };
    let CodeSize::Width(wide) = code.look.size else { panic!("{:?}", code.look) };
    assert!((wide - 3.0).abs() < 0.1 && (at[0] - 2.0).abs() < 0.05 && (at[1] - 2.0).abs() < 0.05, "{at:?} {wide}");
}

/// A person's details, filled in box by box, are what the code says; another code chosen
/// afterwards keeps its own text.
#[test]
fn a_contact_filled_in_is_what_the_code_says() {
    let mut h = harness();
    crate::ui::states::open_state(h.state_mut(), "code-contact");
    h.run();
    h.state_mut().apply_draw();
    let words = h.state().work.doc.vectors[0].words().unwrap().to_string();
    assert!(words.starts_with("BEGIN:VCARD") && words.contains("TEL:+33612345678"), "{words}");
    let prim = Prim::Code { at: [200.0, 100.0], code: Code::new(CodeKind::Qr, "B-0001", 40.0) };
    let id = h.state_mut().work.doc.add_vector(prim.paths(), prim);
    h.state_mut().work.selection.shapes = vec![id];
    h.state_mut().start_draw(DrawKind::Code);
    h.run();
    h.state_mut().apply_draw();
    assert_eq!(h.state().work.doc.vectors[1].words(), Some("B-0001"));
}
