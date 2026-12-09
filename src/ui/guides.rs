//! A guide's own window and menu: where it is, its angle, whether it's locked, and deleting it.
//! Opened with a double click on the guide or from its right-click menu; View > Add a Guide opens it
//! for a new one.

use crate::app::*;
use crate::i18n::tr;
use crate::snap::Guide;
use egui::{Align2, RichText};

impl App {
    /// Opens guide `i`'s window. What it changes can be undone in one step.
    pub(crate) fn open_guide(&mut self, i: usize) {
        if i < self.doc.guides.len() {
            self.checkpoint();
            self.shown.guides = true;
            self.guide_form = Some(i);
        }
    }

    /// A new upright guide through the job's zero, and its window to place it.
    pub(crate) fn add_guide(&mut self) {
        self.checkpoint();
        let zero = self.doc.job.origin();
        let mut g = Guide::straight(true, zero[0]);
        g.pivot = zero[1];
        self.doc.guides.push(g);
        self.shown.guides = true;
        self.guide_form = Some(self.doc.guides.len() - 1);
    }

    pub(crate) fn delete_guide(&mut self, i: usize) {
        if i < self.doc.guides.len() {
            self.checkpoint();
            self.doc.guides.remove(i);
            self.guide_form = None;
            self.status = tr("Guide deleted.").into();
        }
    }

    /// The right-click menu of a guide.
    pub(crate) fn guide_menu(&mut self, ui: &mut egui::Ui, i: usize) {
        use crate::icons::Icon;
        let Some(g) = self.doc.guides.get(i).copied() else { return };
        ui.set_min_width(220.0);
        if crate::ui::worded_button(ui, true, Icon::Edit, tr("Guide properties...")).clicked() {
            self.open_guide(i);
            ui.close();
        }
        let (icon, label) = if g.locked { (Icon::Unlocked, tr("Unlock guide")) } else { (Icon::Locked, tr("Lock guide")) };
        if crate::ui::worded_button(ui, true, icon, label).clicked() {
            self.checkpoint();
            self.doc.guides[i].locked = !g.locked;
            ui.close();
        }
        if crate::ui::worded_button(ui, true, Icon::Delete, tr("Delete guide")).clicked() {
            self.delete_guide(i);
            ui.close();
        }
        ui.separator();
        if crate::ui::worded_button(ui, true, Icon::Trash, tr("Remove All Guides")).clicked() {
            self.checkpoint();
            self.doc.guides.clear();
            self.guide_form = None;
            ui.close();
        }
    }

    pub(crate) fn guide_window(&mut self, ctx: &egui::Context) {
        let Some(i) = self.guide_form else { return };
        let Some(mut g) = self.doc.guides.get(i).copied() else {
            self.guide_form = None;
            return;
        };
        let unit = self.doc.job.unit();
        let zero = self.doc.job.origin();
        let mut open = true;
        let (mut close, mut delete) = (false, false);
        egui::Window::new(tr("Guide"))
            .id(egui::Id::unique("guide-properties"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(260.0)
            .pivot(Align2::RIGHT_TOP)
            .default_pos(self.beside_card(ctx))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 5.0;
                let kind = if !g.is_straight() {
                    2
                } else if g.vertical {
                    0
                } else {
                    1
                };
                if let Some(k) =
                    crate::ui::pictured_pills(ui, &[(None, tr("Vertical")), (None, tr("Horizontal")), (None, tr("At an angle"))], kind)
                {
                    g.set_angle([90.0, 0.0, 45.0][k]);
                }
                // Positions are measured from the job's zero, as on the rulers.
                if g.is_straight() {
                    let axis = if g.vertical { 0 } else { 1 };
                    let mut v = g.at - zero[axis];
                    if crate::ui::labelled(ui, if g.vertical { "X" } else { "Y" }, 70.0, &mut v, 80.0, unit) {
                        g.at = v + zero[axis];
                    }
                } else {
                    ui.label(RichText::new(tr("Through the point")).size(12.0).color(crate::theme::MUTED()));
                    let p = g.point();
                    let (mut x, mut y) = (p[0] - zero[0], p[1] - zero[1]);
                    let a = crate::ui::labelled(ui, "X", 70.0, &mut x, 80.0, unit);
                    let b = crate::ui::labelled(ui, "Y", 70.0, &mut y, 80.0, unit);
                    if a || b {
                        g.through([x + zero[0], y + zero[1]]);
                    }
                }
                let mut angle = g.angle();
                if crate::ui::labelled(ui, tr("Angle"), 70.0, &mut angle, 80.0, "°") {
                    g.set_angle(angle);
                }
                ui.checkbox(&mut g.locked, tr("Locked (it can't be dragged)"));
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if ui.button(tr("Delete guide")).clicked() {
                        delete = true;
                    }
                    ui.add_space((ui.available_width() - 80.0).max(0.0));
                    if crate::ui::wide(ui, tr("Close"), 74.0).clicked() {
                        close = true;
                    }
                });
            });
        if delete {
            self.delete_guide(i);
            return;
        }
        if let Some(slot) = self.doc.guides.get_mut(i) {
            *slot = g;
        }
        if !open || close {
            self.guide_form = None;
        }
    }
}
