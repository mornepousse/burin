//! The screens of text: spelling, fonts and spacing, text on a curve, and a word distorted.

use crate::project::{DrawForm, DrawKind, Prim};
use crate::ui::*;
use crate::{fonts, geom};
use app::LeftForm;

pub(in crate::ui::states) fn spelling(app: &mut App) {
    app.new_file();
    app.start_draw(crate::project::DrawKind::Text);
    if let LeftForm::Draw(f) = &mut app.drawing.in_hand.form {
        f.text = "Attelier de mennuiserie".into();
    }
}

pub(in crate::ui::states) fn kerning(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    let mut style = fonts::TextStyle::default();
    let text = "WAVE\nWOOD";
    // A few clicks between the letters, as one would: W and A closer, A and V closer, the lines closer.
    for gap in [fonts::TextGap::Letter(1), fonts::TextGap::Letter(1), fonts::TextGap::Letter(2), fonts::TextGap::Line(1)] {
        fonts::adjust_gap(text, 1.4, [2.0, 6.0], &mut style, gap, false, true);
    }
    let plain = Prim::Text { at: [2.0, 9.0], height: 1.4, text: "WAVE".into(), style: fonts::TextStyle::default() };
    app.work.doc.add_vector(plain.paths(), plain);
    let prim = Prim::Text { at: [2.0, 6.0], height: 1.4, text: text.into(), style };
    let id = app.work.doc.add_vector(prim.paths(), prim);
    app.work.selection.shapes = vec![id];
}

pub(in crate::ui::states) fn upright(app: &mut App) {
    app.new_file();
    let prim = Prim::Text {
        at: [5.0, 8.5],
        height: 1.0,
        text: "BOIS\nFER".into(),
        style: fonts::TextStyle { vertical: true, ..Default::default() },
    };
    app.work.doc.add_vector(prim.paths(), prim);
    let mut f = DrawForm::new(DrawKind::Text, &app.work.doc.job);
    f.text = "BOIS\nFER".into();
    f.text_style = fonts::TextStyle { vertical: true, ..Default::default() };
    app.drawing.in_hand.form = LeftForm::Draw(f);
}

/// A project opened with texts in fonts this computer doesn't have.
pub(in crate::ui::states) fn missing_fonts(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    for (font, text, y) in
        [("Invented Oldstyle", "Menuiserie", 7.0), ("Invented Oldstyle", "du Moulin", 5.0), ("Imaginary Sans", "Entrée", 3.0)]
    {
        let style = |font: &str| fonts::TextStyle { font: font.into(), ..Default::default() };
        let drawn = Prim::Text { at: [2.0, y], height: 0.9, text: text.into(), style: style("Single Line Roman") };
        app.work.doc.add_vector(drawn.paths(), Prim::Text { at: [2.0, y], height: 0.9, text: text.into(), style: style(font) });
    }
    app.shape_windows.notice_missing_fonts(&app.work);
}

pub(in crate::ui::states) fn textfit(app: &mut App) {
    app.new_file();
    let plate = app.work.doc.add_vector(
        vec![geom::Path::closed(geom::rect([5.0, 5.0], 8.0, 3.0, 0.4))],
        Prim::Rect { c: [5.0, 5.0], w: 8.0, h: 3.0, corner: 0.4 },
    );
    app.work.selection.shapes = vec![plate];
    let mut f = DrawForm::new(DrawKind::Text, &app.work.doc.job);
    f.text = "Atelier".into();
    f.fill_percent = 85.0;
    if let Some((at, height)) = fonts::fit_in_box(&f.text, &f.text_style, [1.0, 3.5], [9.0, 6.5], f.fill_percent) {
        f.c = at;
        f.text_height = height;
    }
    app.drawing.in_hand.form = LeftForm::Draw(f);
}

pub(in crate::ui::states) fn fonts(app: &mut App) {
    font_list(app, String::new());
}

pub(in crate::ui::states) fn fonts_symbols(app: &mut App) {
    font_list(app, "Awesome".into());
}

/// The font list open on the single-line fonts.
pub(in crate::ui::states) fn fonts_single_line(app: &mut App) {
    font_list(app, String::new());
    if let LeftForm::Draw(f) = &mut app.drawing.in_hand.form {
        f.text_style = fonts::TextStyle { font: fonts::SINGLE_LINE[1].name.into(), ..Default::default() };
    }
}

/// A French sentence in every single-line font, in two columns, with each font's name.
pub(in crate::ui::states) fn single_line_sheet(app: &mut App) {
    const ROW: f64 = 22.0;
    const COLUMN: f64 = 480.0;
    app.new_file();
    let rows = fonts::SINGLE_LINE.len().div_ceil(2);
    app.work.doc.set_units(crate::project::Units::Mm);
    app.work.doc.job.set_width(2.0 * COLUMN);
    app.work.doc.job.set_height(ROW * (rows as f64 + 0.6));
    app.drawing.in_hand.form = LeftForm::None;
    for (i, font) in fonts::SINGLE_LINE.iter().enumerate() {
        let (x, y) = ((i / rows) as f64 * COLUMN + 8.0, app.work.doc.job.height() - ROW * (1.0 + (i % rows) as f64));
        let name = Prim::Text { at: [x, y + 2.0], height: 3.5, text: font.label().into(), style: Default::default() };
        let style = fonts::TextStyle { font: font.name.into(), ..Default::default() };
        let text = "Voix ambiguë d'un cœur : « Ça va », près d'Évry, 25 €, n° 7".into();
        let sentence = Prim::Text { at: [x + 48.0, y], height: 6.8, text, style };
        for prim in [name, sentence] {
            app.work.doc.add_vector(prim.paths(), prim);
        }
    }
    app.work.selection.shapes.clear();
}

/// Lines of text in several fonts, the text form open, and the font list open on the fonts whose name holds `filter`.
fn font_list(app: &mut App, filter: String) {
    app.new_file();
    let started = crate::platform::Instant::now();
    let installed = fonts::families();
    eprintln!("{} font families found in {:?}", installed.len(), started.elapsed());
    let system = ["Acens", "DejaVu Serif", "DejaVu Sans"]
        .iter()
        .find(|n| installed.iter().any(|f| f.name == **n))
        .map_or(String::new(), |n| n.to_string());
    let lines = [
        (8.0, fonts::TextStyle::default(), "Burin"),
        (5.5, fonts::TextStyle { font: "Single Line Sans".into(), ..Default::default() }, "Single line"),
        (3.0, fonts::TextStyle { font: "Single Line Script".into(), italic: false, ..Default::default() }, "Script"),
        (0.8, fonts::TextStyle { font: system.clone(), bold: true, ..Default::default() }, "Bois & Fer"),
    ];
    for (y, style, text) in lines {
        let prim = Prim::Text { at: [1.0, y], height: 1.2, text: text.into(), style };
        app.work.doc.add_vector(prim.paths(), prim);
    }
    let mut f = DrawForm::new(DrawKind::Text, &app.work.doc.job);
    f.text = "Bois & Fer".into();
    app.shape_forms.open_font_list = Some(filter);
    f.text_style = fonts::TextStyle { font: system, bold: true, ..Default::default() };
    app.drawing.in_hand.form = LeftForm::Draw(f);
}

pub(in crate::ui::states) fn distort(app: &mut App) {
    word_to_distort(app);
}

pub(in crate::ui::states) fn distorted(app: &mut App) {
    let word = word_to_distort(app);
    app.drawing.distort.apply_envelope(
        &mut app.work,
        &mut app.drawing.rules,
        drawing::types::EnvelopeKind::BoundingBox,
        app.drawing.in_hand.form.wants_own_box(),
    );
    let c = app.drawing.distort.envelope.as_ref().unwrap().corners;
    app.drawing.distort.move_envelope_corner(&mut app.work, 2, [c[2][0] + 0.5, c[2][1] + 2.2]);
    app.drawing.distort.move_envelope_corner(&mut app.work, 3, [c[3][0] - 0.5, c[3][1] + 0.6]);
    app.work.selection.shapes = vec![word];
}

/// A word selected, the distort form open. Returns the word's number.
fn word_to_distort(app: &mut App) -> u64 {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    let text = Prim::Text { at: [2.2, 4.0], height: 1.6, text: "Burin".into(), style: Default::default() };
    let word = app.work.doc.add_vector(text.paths(), text);
    app.work.selection.shapes = vec![word];
    app.drawing.in_hand.start_xform(&app.work, &mut app.layout, app::Xform::Distort);
    word
}

/// A text on an arch, slid along it, its settings open.
pub(in crate::ui::states) fn text_on_curve(app: &mut App) {
    app.new_file();
    app.drawing.in_hand.form = LeftForm::None;
    app.layout.screen = app::Screen::Work;
    let arch = geom::Path::open(geom::circle([6.0, 4.0], 4.0).into_iter().filter(|p| p[1] >= 4.0).collect());
    let curve = app.work.doc.add_vector(vec![arch], Prim::Free);
    let prim = Prim::Text { at: [1.0, 1.0], height: 1.0, text: "Burin".into(), style: Default::default() };
    let text = app.work.doc.add_vector(prim.paths(), prim);
    app.work.selection.shapes = vec![text, curve];
    app.drawing.in_hand.start_xform(&app.work, &mut app.layout, app::Xform::TextOnCurve);
    if let LeftForm::Xform(f) = &mut app.drawing.in_hand.form {
        f.curve_share = Some(0.4);
    }
    app.drawing.apply_xform(&mut app.work, &mut app.model3d);
}
