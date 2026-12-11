//! QR codes, bar codes and the others in the Draw panel: which kind, what it says, how large.

use crate::codes::{Code, CodeError, CodeKind, CodeRemark, CodeShape, CodeShapes, CodeSize, Correction};
use crate::i18n::tr;
use crate::project::DrawForm;
use crate::ui::theme::{ERROR, MUTED, WARNING};
use crate::ui::*;
use egui::{RichText, TextEdit, Ui};
use tool_row::tool_row;

mod codes_state;
mod contents;
mod kind_list;
mod pictures;
pub(super) mod series;
mod tool_row;

pub(crate) use codes_state::CodesState;

impl CodesState {
    /// The kind of the code and its text.
    pub(in crate::ui) fn code_text_fields(&mut self, ui: &mut Ui, code: &mut Code) {
        ui.spacing_mut().item_spacing.y = 4.0;
        self.kind_button(ui, code);
        icon_caps(ui, icons::Icon::Text, tr("Text"));
        if self.contents_fields(ui, code) {
            return;
        }
        ui.add(TextEdit::multiline(&mut code.text).desired_rows(2).desired_width(f32::INFINITY));
        match code.shapes() {
            Err(why) if why != CodeError::Size => note(ui, &why.text(), ERROR),
            _ => note(ui, code.kind.accepts(), MUTED()),
        }
    }
}

/// The size of the code, how it is drawn, and the tool to cut it with.
pub(in crate::ui) fn code_size_fields(work: &Work, ui: &mut Ui, f: &mut DrawForm, unit: &str) {
    size_fields(ui, f, unit);
    if let Ok(shapes) = f.code.shapes() {
        sizes_note(ui, &shapes, f.code.kind, unit);
    }
    tool_row(work, ui, f);
    remarks(ui, f);
    look_fields(ui, &mut f.code);
}

/// A small line that says something about the code.
fn note(ui: &mut Ui, text: &str, colour: egui::Color32) {
    ui.add(egui::Label::new(RichText::new(text).size(11.5).color(colour)).wrap());
}

/// What is worth knowing about the code: what keeps it from being read stands out.
fn remarks(ui: &mut Ui, f: &DrawForm) {
    let [across, up] = f.by.stretch();
    let too_wide = |diameter: f64| f.code.shapes().is_ok_and(|shapes| !shapes.lets_through(diameter / across.min(up)));
    if f.code_tool.is_some_and(too_wide) {
        note(ui, CodeRemark::TooFine.text(), WARNING);
    }
    for remark in f.code.remarks(f.by.mirrors()) {
        note(ui, remark.text(), if remark == CodeRemark::Mirrored { WARNING } else { MUTED() });
    }
}

/// How large what is cut is, the whole code, and its smallest part.
fn sizes_note(ui: &mut Ui, shapes: &CodeShapes, kind: CodeKind, unit: &str) {
    let Some((lo, hi)) = crate::geom::bbox(&shapes.paths) else { return };
    let [across, up, width, height, module] = [hi[0] - lo[0], hi[1] - lo[1], shapes.width, shapes.height, shapes.module].map(short);
    note(ui, &tf!("What is cut: {} × {} {}.", across, up, unit), MUTED());
    if (&across, &up) != (&width, &height) {
        note(ui, &tf!("With the empty room around it: {} × {} {}.", width, height, unit), MUTED());
    }
    note(ui, &tf!("{}: {} {}.", module_name(kind), module, unit), MUTED());
}

/// A size to show, in no more figures than matter.
fn short(size: f64) -> String {
    crate::cam::toolpath::trim((size * 100.0).round() / 100.0)
}

/// What the smallest part of the code is called.
fn module_name(kind: CodeKind) -> &'static str {
    match kind.shape() {
        CodeShape::Squares => tr("One square"),
        CodeShape::Bars => tr("Thinnest bar"),
        CodeShape::Dots => tr("One dot and its gap"),
        CodeShape::Hexagons => tr("One hexagon"),
    }
}

/// The width of the code, whole or of its smallest part, and the height of its bars.
fn size_fields(ui: &mut Ui, f: &mut DrawForm, unit: &str) {
    let by_module = matches!(f.code.look.size, CodeSize::Module(_));
    if let Some(k) = pills(ui, &[tr("Whole width"), module_name(f.code.kind)], usize::from(by_module)) {
        if let Ok(shapes) = f.code.shapes() {
            f.code.look.size = if k == 1 { CodeSize::Module(shapes.module) } else { CodeSize::Width(shapes.width) };
            f.formulas.remove("code_width");
            f.formulas.remove("code_module");
        }
    }
    let (label, key, size) = match &mut f.code.look.size {
        CodeSize::Width(width) => (tr("Width"), "code_width", width),
        CodeSize::Module(module) => (tr("Size"), "code_module", module),
    };
    labelled_formula(ui, label, 54.0, size, f.formulas.entry(key.into()).or_default(), 54.0, unit);
    if f.code.kind.is_bars() {
        let sum = f.formulas.entry("bar_height".into()).or_default();
        labelled_formula(ui, tr("Bar height"), 54.0, &mut f.code.look.bar_height, sum, 54.0, unit);
    }
}

/// How much of the code may be spoiled, its check digit, and how it is cut.
fn look_fields(ui: &mut Ui, code: &mut Code) {
    ui.add_space(4.0);
    if code.kind.correction_is_a_choice() {
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Read though spoiled:"));
            egui::ComboBox::from_id_salt("code-correction").selected_text(code.options.correction.name()).show_ui(ui, |ui| {
                for correction in Correction::ALL {
                    ui.selectable_value(&mut code.options.correction, correction, correction.name());
                }
            });
        })
        .response
        .on_hover_text(tr("How much of the code can be scratched or dirty and still be read. More makes the code finer."));
    }
    if code.kind.check_digit_is_a_choice() {
        ui.checkbox(&mut code.options.check_digit, tr("Add a check digit"));
    }
    ui.checkbox(&mut code.look.quiet_zone, tr("Count the empty room around it"))
        .on_hover_text(tr("Readers need nothing to be drawn just around the code. The sizes above hold that room."));
    ui.checkbox(&mut code.look.inverted, tr("Cut the light parts"))
        .on_hover_text(tr("For dark material that shows light where it is cut: what stays is the code."));
}

/// The code drawn with the mouse: as wide as dragged, its bars as tall.
pub(super) fn dragged(code: &mut Code, width: f64, height: f64) {
    if code.kind.is_bars() {
        code.look.size = CodeSize::Width(width);
        code.look.bar_height = height;
    } else {
        code.look.size = CodeSize::Width(width.max(height));
    }
}
