//! A guide's own window and menu: where it is, its angle, whether it's locked, and deleting it.
//! Opened with a double click on the guide or from its right-click menu; View > Add a Guide opens it
//! for a new one.

use crate::i18n::tr;
use crate::project::Guide;
use crate::ui::app::*;
use crate::ui::dialog;
use crate::ui::icons::Icon;
use crate::ui::model::viewprefs::ShownState;
use egui::{Align2, RichText};

impl DrawingBoard {
    /// Opens guide `i`'s window. What it changes can be undone in one step.
    pub(super) fn open_guide(&mut self, work: &mut Work, shown: &mut ShownState, i: usize) {
        if i < work.doc.guides.len() {
            work.checkpoint();
            shown.guides = true;
            self.guide_form = Some(i);
        }
    }

    /// A new upright guide through the job's zero, and its window to place it.
    pub(in crate::ui) fn add_guide(&mut self, work: &mut Work, shown: &mut ShownState) {
        work.checkpoint();
        let zero = work.doc.job.origin();
        let mut g = Guide::straight(true, zero[0]);
        g.pivot = zero[1];
        work.doc.guides.push(g);
        shown.guides = true;
        self.guide_form = Some(work.doc.guides.len() - 1);
    }

    fn delete_guide(&mut self, work: &mut Work, i: usize) {
        if i < work.doc.guides.len() {
            work.checkpoint();
            work.doc.guides.remove(i);
            self.guide_form = None;
            work.notices.status = tr("Guide deleted.").into();
        }
    }
}

/// The right-click menu of a guide.
pub(super) fn guide_menu(board: &mut DrawingBoard, work: &mut Work, shown: &mut ShownState, ui: &mut egui::Ui, i: usize) {
    let Some(g) = work.doc.guides.get(i).copied() else { return };
    ui.set_min_width(220.0);
    if crate::ui::worded_button(ui, true, Icon::Edit, tr("Guide properties...")).clicked() {
        board.open_guide(work, shown, i);
        ui.close();
    }
    let (icon, label) = if g.locked { (Icon::Unlocked, tr("Unlock guide")) } else { (Icon::Locked, tr("Lock guide")) };
    if crate::ui::worded_button(ui, true, icon, label).clicked() {
        work.checkpoint();
        work.doc.guides[i].locked = !g.locked;
        ui.close();
    }
    if crate::ui::worded_button(ui, true, Icon::Delete, tr("Delete guide")).clicked() {
        board.delete_guide(work, i);
        ui.close();
    }
    ui.separator();
    if crate::ui::worded_button(ui, true, Icon::Trash, tr("Remove All Guides")).clicked() {
        work.checkpoint();
        work.doc.guides.clear();
        board.guide_form = None;
        ui.close();
    }
}

pub(in crate::ui) fn guide_window(board: &mut DrawingBoard, work: &mut Work, layout: &WindowLayout, ctx: &egui::Context) {
    let Some(i) = board.guide_form else { return };
    let Some(mut g) = work.doc.guides.get(i).copied() else {
        board.guide_form = None;
        return;
    };
    let unit = work.doc.job.unit();
    let zero = work.doc.job.origin();
    let mut open = true;
    let (mut close, mut delete) = (false, false);
    dialog::tool_window_at(tr("Guide"), "guide-properties", &mut open, Align2::RIGHT_TOP, layout.beside_card(ctx))
        .default_width(260.0)
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            guide_fields(ui, &mut g, zero, unit);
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
        board.delete_guide(work, i);
        return;
    }
    if let Some(slot) = work.doc.guides.get_mut(i) {
        *slot = g;
    }
    if !open || close {
        board.guide_form = None;
    }
}

/// The settings of a guide: which way it runs, where it is from the job's zero, its angle, and whether it's locked.
fn guide_fields(ui: &mut egui::Ui, g: &mut Guide, zero: [f64; 2], unit: &str) {
    let kind = if !g.is_straight() {
        2
    } else if g.vertical {
        0
    } else {
        1
    };
    if let Some(k) = crate::ui::pictured_pills(ui, &[(None, tr("Vertical")), (None, tr("Horizontal")), (None, tr("At an angle"))], kind) {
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
        ui.label(RichText::new(tr("Through the point")).size(12.0).color(crate::ui::theme::MUTED()));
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
}
