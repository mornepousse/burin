//! The screens of codes: their form, in a wide and a narrow panel, and the list of their kinds.

use crate::codes::{Code, CodeKind};
use crate::ui::app::{App, DrawKind, LeftForm, Prim};
use crate::ui::side_panels::PanelSide;

/// A code drawn on a millimetre job, its form open.
fn drawn(app: &mut App, kind: CodeKind, text: &str) {
    app.metric_by_default = true;
    app.new_file();
    let prim = Prim::Code { at: [60.0, 120.0], code: Code::new(kind, text, 120.0) };
    let id = app.doc.add_vector(prim.paths(), prim);
    app.selected = vec![id];
    app.start_draw(DrawKind::Code);
}

pub(in crate::ui::states) fn code(app: &mut App) {
    drawn(app, CodeKind::Qr, "https://example.org/A-0007");
    if let LeftForm::Draw(f) = &mut app.left {
        f.code_tool = Some(3.175);
    }
}

pub(in crate::ui::states) fn code_narrow(app: &mut App) {
    code(app);
    app.side_panels.choose(PanelSide::Left, 240.0);
}

pub(in crate::ui::states) fn code_bars(app: &mut App) {
    drawn(app, CodeKind::Code128, "A-0007");
    app.side_panels.choose(PanelSide::Left, 240.0);
}

pub(in crate::ui::states) fn code_wrong(app: &mut App) {
    drawn(app, CodeKind::Ean13, "4006381333932");
    app.side_panels.choose(PanelSide::Left, 240.0);
}

pub(in crate::ui::states) fn code_contact(app: &mut App) {
    code_narrow(app);
    if let LeftForm::Draw(f) = &app.left {
        app.codes.fill_in_contact(&f.code.text, "Anne", "Martin", "+33 6 12 34 56 78");
    }
}

pub(in crate::ui::states) fn code_list(app: &mut App) {
    code(app);
    app.codes.open_list("");
}

pub(in crate::ui::states) fn code_search(app: &mut App) {
    code_narrow(app);
    app.codes.open_list("colis");
}
