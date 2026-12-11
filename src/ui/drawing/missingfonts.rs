//! The texts of a project written in fonts this computer doesn't have: they keep the shapes they were
//! drawn with until the person chooses another font for them.

use crate::i18n::tr;
use crate::project::{Doc, Vector};
use crate::ui::app::*;
use crate::ui::dialog;
use crate::{fonts, geom};
use egui::RichText;

/// How near a text must be to what Burin would draw now to count as the same, in the drawing's unit.
const SAME_LETTERS: f64 = 1e-3;

/// The Missing Fonts window: the fonts chosen so far in place of those the computer doesn't have.
#[derive(Clone, Debug, Default)]
pub(in crate::ui) struct MissingFonts {
    instead: std::collections::BTreeMap<String, fonts::TextStyle>,
}

impl App {
    /// Opens the window when the project just opened has texts in fonts this computer doesn't have.
    pub(in crate::ui) fn notice_missing_fonts(&mut self) {
        self.shape_windows.missing_fonts = (!missing_in(&self.work.doc).is_empty()).then(MissingFonts::default);
    }

    /// Whether text `id` still has the letters of a font this computer doesn't have, which drawing it
    /// again would lose: the window that offers another font then opens.
    pub(super) fn ask_for_its_font(&mut self, id: u64) -> bool {
        let keeps = self.work.doc.vectors.iter().find(|v| v.id == id).is_some_and(keeps_a_missing_font);
        if keeps {
            self.shape_windows.missing_fonts.get_or_insert_default();
        }
        keeps
    }

    pub(in crate::ui) fn missing_fonts_window(&mut self, ctx: &egui::Context) {
        let Some(mut form) = self.shape_windows.missing_fonts.take() else { return };
        let missing = missing_in(&self.work.doc);
        let (mut open, mut close) = (!missing.is_empty(), false);
        let mut swap = None;
        dialog::tool_window(ctx, tr("Missing fonts"), "missing-fonts", &mut open).default_width(400.0).show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.label(tr("This computer doesn't have every font of this project. The letters drawn with them are kept, and can be cut as they are. To change their words, choose another font: they are then drawn again."));
            for (font, texts) in &missing {
                ui.separator();
                let said = tn!(*texts, "{}: {} text", "{}: {} texts", font, texts);
                ui.label(RichText::new(said).strong());
                let instead = form.instead.entry(font.clone()).or_default();
                ui.horizontal(|ui| {
                    ui.push_id(font, |ui| super::fontpick::font_box(ui, &mut instead.font));
                    if crate::ui::primary(ui, tr("Replace"), 90.0).clicked() {
                        swap = Some((font.clone(), instead.font.clone()));
                    }
                });
            }
            ui.separator();
            super::fontfiles::font_file_button(ui);
            close = ui.button(tr("Keep the letters as they are")).clicked();
        });
        if let Some((from, to)) = swap {
            self.replace_font(&from, &to);
        }
        if open && !close && !missing_in(&self.work.doc).is_empty() {
            self.shape_windows.missing_fonts = Some(form);
        }
    }

    /// Draws every text written in font `from` again in font `to`, where and how it stands.
    pub(in crate::ui) fn replace_font(&mut self, from: &str, to: &str) {
        self.work.checkpoint();
        for v in &mut self.work.doc.vectors {
            let mut uses = false;
            v.each(&mut |m| uses |= m.font() == Some(from));
            if !uses {
                continue;
            }
            v.settle_members();
            v.each_mut(&mut |m| {
                if m.font() == Some(from) {
                    m.set_font(to);
                }
            });
            v.refresh_group_paths();
        }
        self.work.notices.status = tf!("The texts in {} are now in {}.", from, fonts::shown_name(to));
    }
}

/// The fonts the texts of a project are written in that this computer doesn't have, and how many texts.
pub(super) fn missing_in(doc: &Doc) -> Vec<(String, usize)> {
    let mut found = std::collections::BTreeMap::new();
    for v in &doc.vectors {
        v.each(&mut |m| {
            if let Some(font) = m.font().filter(|f| !fonts::has_font(f)) {
                *found.entry(font.to_string()).or_insert(0) += 1;
            }
        });
    }
    found.into_iter().collect()
}

/// Whether a text is in a font this computer doesn't have, and isn't as Burin's own would draw it.
pub(super) fn keeps_a_missing_font(v: &Vector) -> bool {
    if v.font().is_none_or(fonts::has_font) {
        return false;
    }
    let now = v.on_curve.as_ref().map_or_else(|| v.prim.paths(), |on| on.paths());
    !geom::same_points(&now, &v.paths, SAME_LETTERS)
}
