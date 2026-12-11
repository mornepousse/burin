//! The screens of codes: their form, in a wide and a narrow panel, and the list of their kinds.

use crate::codes::{Code, CodeKind};
use crate::project::{DrawKind, Prim};
use crate::ui::app::{App, LeftForm};
use crate::ui::side_panels::PanelSide;

/// A code drawn on a millimetre job, its form open.
fn drawn(app: &mut App, kind: CodeKind, text: &str) {
    app.files.metric_by_default = true;
    app.new_file();
    let prim = Prim::Code { at: [60.0, 120.0], code: Code::new(kind, text, 120.0) };
    let id = app.work.doc.add_vector(prim.paths(), prim);
    app.work.selection.shapes = vec![id];
    app.start_draw(DrawKind::Code);
}

pub(in crate::ui::states) fn code(app: &mut App) {
    drawn(app, CodeKind::Qr, "https://example.org/A-0007");
    if let LeftForm::Draw(f) = &mut app.drawing.in_hand.form {
        f.code_tool = Some(3.175);
    }
}

pub(in crate::ui::states) fn code_narrow(app: &mut App) {
    code(app);
    app.layout.side_panels.choose(PanelSide::Left, 240.0);
}

pub(in crate::ui::states) fn code_bars(app: &mut App) {
    drawn(app, CodeKind::Code128, "A-0007");
    app.layout.side_panels.choose(PanelSide::Left, 240.0);
}

pub(in crate::ui::states) fn code_wrong(app: &mut App) {
    drawn(app, CodeKind::Ean13, "4006381333932");
    app.layout.side_panels.choose(PanelSide::Left, 240.0);
}

pub(in crate::ui::states) fn code_contact(app: &mut App) {
    code_narrow(app);
    if let LeftForm::Draw(f) = &app.drawing.in_hand.form {
        app.shape_windows.codes.fill_in_contact(&f.code.text, "Anne", "Martin", "+33 6 12 34 56 78");
    }
}

pub(in crate::ui::states) fn code_list(app: &mut App) {
    code(app);
    app.shape_windows.codes.open_list("");
}

pub(in crate::ui::states) fn code_search(app: &mut App) {
    code_narrow(app);
    app.shape_windows.codes.open_list("colis");
}

/// A code turned over, of a kind no reader could check, and too fine for its tool.
pub(in crate::ui::states) fn code_remarks(app: &mut App) {
    drawn(app, CodeKind::HanXin, "A-0007");
    app.work.map_selected(|p| [400.0 - p[0], p[1]]);
    app.start_draw(DrawKind::Code);
    app.layout.side_panels.choose(PanelSide::Left, 240.0);
    if let LeftForm::Draw(f) = &mut app.drawing.in_hand.form {
        f.code_tool = Some(6.0);
    }
}

/// Copies to number, each with its code.
pub(in crate::ui::states) fn code_copies(app: &mut App) {
    drawn(app, CodeKind::Qr, "https://example.org/{a:4}");
    app.drawing.in_hand.form = LeftForm::None;
    // A document without a variable yet takes this one.
    let _ = app.set_variables(vec![crate::formula::Variable { name: "a".into(), value: 1.0 }]);
    app.shape_windows.open_var_copy(&mut app.work);
    if let Some(f) = &mut app.shape_windows.var_copy {
        (f.copies.cols, f.copies.rows) = (4, 2);
        f.copies.steps = vec![("a".into(), 1.0)];
    }
}
