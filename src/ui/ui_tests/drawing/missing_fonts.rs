//! Texts of a project in fonts this computer doesn't have.

use super::*;
use crate::fonts::TextStyle;
use crate::geom::Path;

const MISSING: &str = "Invented Oldstyle";

fn style(font: &str) -> TextStyle {
    TextStyle { font: font.into(), ..Default::default() }
}

fn text(font: &str, at: [f64; 2]) -> Prim {
    Prim::Text { at, height: 1.0, text: "Bois".into(), style: style(font) }
}

/// A text drawn on another computer, in a font this one doesn't have: its letters stand for that font's.
fn missing_text(h: &mut Harness<'static, App>, at: [f64; 2]) -> u64 {
    h.state_mut().work.doc.add_vector(text("Single Line Roman", at).paths(), text(MISSING, at))
}

fn paths_of(h: &Harness<'static, App>, id: u64) -> Vec<Path> {
    h.state().work.doc.vectors.iter().find(|v| v.id() == id).expect("still there").paths.clone()
}

#[test]
fn a_text_in_a_missing_font_keeps_its_letters_until_another_is_chosen() {
    let mut h = job_with_square([8.0, 8.0]);
    let (one, two) = (missing_text(&mut h, [1.0, 1.0]), missing_text(&mut h, [1.0, 4.0]));
    h.state_mut().work.selection.shapes = vec![one];
    let before = paths_of(&h, one);
    assert!(h.state_mut().edit_selected_shape());
    h.run();
    h.get_by_label("Invented Oldstyle: 2 texts");
    assert!(matches!(h.state().drawing.in_hand.form, LeftForm::None), "not its form, which would draw it in another font");
    assert_eq!(paths_of(&h, one), before);
    click(&mut h, "Keep the letters as they are");
    assert!(h.state().shape_windows.missing_fonts.is_none());
    assert_eq!(paths_of(&h, one), before);
    // Chosen, the font goes to every text that was in the missing one.
    h.state_mut().replace_font(MISSING, "Single Line Relief");
    for (id, at) in [(one, [1.0, 1.0]), (two, [1.0, 4.0])] {
        assert_eq!(paths_of(&h, id), text("Single Line Relief", at).paths());
    }
    h.state_mut().work.selection.shapes = vec![one];
    assert!(h.state_mut().edit_selected_shape());
    assert!(matches!(&h.state().drawing.in_hand.form, LeftForm::Draw(f) if f.text == "Bois"), "its form opens again");
    h.state_mut().do_undo();
    assert_eq!(paths_of(&h, one), before, "one step to undo");
}

#[test]
fn the_font_is_replaced_in_groups_and_along_curves_too() {
    let mut h = job_with_square([8.0, 8.0]);
    let (one, other) = (missing_text(&mut h, [1.0, 1.0]), missing_text(&mut h, [1.0, 4.0]));
    h.state_mut().work.selection.shapes = vec![one, other];
    h.state_mut().group_selected();
    let group = h.state().work.doc.vectors.iter().find(|v| v.is_group()).expect("a group").id();
    let on = crate::fonts::curve_text::CurveText {
        text: "Bois".into(),
        height: 1.0,
        style: style(MISSING),
        home: [0.0, 0.0],
        curve: 0,
        route: Path::open(vec![[0.0, 0.0], [9.0, 0.0]]),
        spacing: 1.0,
        above: 0.0,
        turns: true,
        back: false,
        place: crate::fonts::curve_text::Place::Start,
    };
    let curved = h.state_mut().work.doc.add_vector(vec![Path::open(vec![[0.0, 0.0], [1.0, 1.0]])], Prim::Free);
    h.state_mut().work.doc.vectors.iter_mut().find(|v| v.id() == curved).unwrap().on_curve = Some(Box::new(on.clone()));
    h.state_mut().replace_font(MISSING, "Single Line Relief");
    let wanted: Vec<Path> = [[1.0, 1.0], [1.0, 4.0]].iter().flat_map(|at| text("Single Line Relief", *at).paths()).collect();
    assert!(crate::geom::same_points(&paths_of(&h, group), &wanted, 1e-6));
    assert_eq!(paths_of(&h, curved), crate::fonts::curve_text::CurveText { style: style("Single Line Relief"), ..on }.paths());
}

#[test]
fn opening_a_project_says_which_fonts_are_missing() {
    let mut h = job_with_square([8.0, 8.0]);
    missing_text(&mut h, [1.0, 1.0]);
    let file = scratch_folder("missing-fonts").join("sign.burin");
    h.state_mut().save_to(file.clone()).unwrap();
    h.state_mut().open_path(file).unwrap();
    h.run();
    h.get_by_label("Invented Oldstyle: 1 text");
    assert!(!h.state().work.dirty, "saying so changes nothing");
    click(&mut h, "Replace");
    assert!(h.state().shape_windows.missing_fonts.is_none());
    assert!(h.state().work.doc.vectors.iter().any(|v| v.font() == Some("")), "in Burin's own, the one offered first");
}

#[test]
fn a_font_file_brought_into_the_job_is_the_one_the_text_is_written_in() {
    let mut h = job_with_square([8.0, 8.0]);
    h.state_mut().start_draw(crate::project::DrawKind::Text);
    let file = scratch_folder("font-file").join("Any name.ttf");
    std::fs::write(&file, epaint_default_fonts::UBUNTU_LIGHT).unwrap();
    h.state_mut().import_files(&[file]);
    h.run();
    let LeftForm::Draw(f) = &h.state().drawing.in_hand.form else { panic!("the text form stays open") };
    assert!(f.text_style.font.starts_with("Ubuntu") && crate::fonts::has_font(&f.text_style.font), "{}", f.text_style.font);
    assert!(h.state().work.notices.message.is_none());
    let broken = scratch_folder("broken-font").join("broken.otf");
    std::fs::write(&broken, "nothing").unwrap();
    h.state_mut().import_files(&[broken]);
    assert!(h.state().work.notices.message.as_ref().is_some_and(|m| m.contains("broken.otf")));
}
