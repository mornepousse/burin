//! Ready-made contents for a square code: forms that write the text a phone understands as a web
//! address, a Wi-Fi network, a person to keep.

use super::note;
use crate::codes::Code;
use crate::i18n::tr;
use crate::ui::app::App;
use crate::ui::icons;
use crate::ui::theme::ERROR;
use egui::{vec2, Sense, Ui};

mod content_kind;
mod contents_form;
mod fields;

pub(super) use content_kind::ContentKind;
pub(super) use contents_form::ContentsForm;

impl App {
    /// What the code is to hold, and what to fill in for it. False for a text typed as it is, or
    /// in a code too small for the rest.
    pub(super) fn contents_fields(&mut self, ui: &mut Ui, code: &mut Code) -> bool {
        if !code.kind.holds_any_text() {
            return false;
        }
        let form = &mut self.shape_windows.codes.contents;
        form.follow(&code.text);
        if let Some(kind) = kind_choice(ui, form.kind()) {
            form.choose(kind, &code.text);
        }
        if form.kind() == ContentKind::Text {
            return false;
        }
        fields::contents_fields(ui, form);
        match form.text() {
            Ok(text) => {
                if form.changed(&text) {
                    code.text = text;
                }
                if let Err(why) = code.shapes() {
                    note(ui, &why.text(), ERROR);
                }
            }
            // Nothing is wrong yet with what hasn't been filled in.
            Err(_) if form.is_blank() => {}
            Err(why) => note(ui, &why, ERROR),
        }
        true
    }
}

/// The list of contents. The one clicked.
fn kind_choice(ui: &mut Ui, now: ContentKind) -> Option<ContentKind> {
    let mut chosen = None;
    let icon = |ui: &mut Ui, kind: ContentKind| {
        let (place, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
        icons::paint(ui.painter(), place, kind.icon(), true);
    };
    ui.horizontal(|ui| {
        icon(ui, now);
        egui::ComboBox::from_id_salt("code-contents").selected_text(now.name()).width(ui.available_width() - 8.0).show_ui(ui, |ui| {
            for kind in ContentKind::ALL {
                ui.horizontal(|ui| {
                    icon(ui, kind);
                    if ui.selectable_label(kind == now, kind.name()).clicked() {
                        chosen = Some(kind);
                    }
                });
            }
        });
    })
    .response
    .on_hover_text(tr("What a phone does with the code: open a web page, join a Wi-Fi network, keep a person's details."));
    chosen
}
