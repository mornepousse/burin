//! The Butterfly Keys window: the key's sizes, how many, how deep, and the cutter.

use super::make_keys;
use crate::i18n::tr;
use crate::ui::app::*;
use crate::ui::dialog::FitsTheScreen;
use crate::ui::theme::{ERROR, MUTED};
use egui::{Align2, RichText};

/// How many keys can be asked for along one joint, at the outside.
const KEY_LIMIT: usize = 50;

impl ShapeWindows {
    /// The Butterfly Keys window, while open.
    pub(in crate::ui) fn keys_window(&mut self, ctx: &egui::Context, work: &mut Work) {
        let Some(mut f) = self.keys.take() else { return };
        let unit = work.doc.job.unit();
        let mut open = true;
        let mut make = false;
        egui::Window::new(tr("Butterfly Keys"))
            .id(egui::Id::unique("butterfly-keys"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(360.0)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .show_fitting(ctx, |ui| {
                ui.label(RichText::new(tr("Bow-tie keys across the line chosen, to hold two boards together.")).size(11.5).color(MUTED()));
                ui.add_space(4.0);
                egui::Grid::new("butterfly-keys").num_columns(3).spacing([8.0, 4.0]).show(ui, |ui| {
                    let rows: [(&str, &mut f64); 6] = [
                        (tr("Length"), &mut f.key.length),
                        (tr("End width"), &mut f.key.width),
                        (tr("Waist"), &mut f.key.waist),
                        (tr("Pocket depth"), &mut f.depth),
                        (tr("Key play"), &mut f.key.play),
                        (tr("Cutter diameter"), &mut f.key.cutter),
                    ];
                    for (name, value) in rows {
                        ui.label(name);
                        crate::ui::number(ui, value, 64.0);
                        ui.label(unit);
                        ui.end_row();
                    }
                    ui.label(tr("How many"));
                    ui.add(egui::DragValue::new(&mut f.count).range(1..=KEY_LIMIT));
                    ui.end_row();
                });
                if let Err(problem) = f.key.check() {
                    ui.label(RichText::new(super::said(problem)).color(ERROR));
                }
                if let Some(why) = &f.problem {
                    ui.label(RichText::new(why).color(ERROR));
                }
                ui.add_space(4.0);
                make = ui.button(tr("Make the keys")).clicked();
            });
        if make {
            match make_keys(work, &f) {
                Ok(()) => return,
                Err(why) => f.problem = Some(why),
            }
        }
        if open {
            self.keys = Some(f);
        }
    }
}
