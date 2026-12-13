//! A guide's own window and menu: where it is, its angle, whether it's locked, and deleting it.
//! Opened with a double click on the guide or from its right-click menu; View > Add a Guide opens it
//! for a new one.

use crate::i18n::tr;
use crate::project::Guide;
use crate::ui::app::*;
use crate::ui::dialog;
use crate::ui::dialog::FitsTheScreen;
use crate::ui::drawing::canvas::View2dState;
use crate::ui::icons::Icon;
use crate::ui::theme::MUTED;
use egui::{Align2, RichText};

/// The guides' windows: the menu and the window open for one of them. The guides themselves are in
/// the project.
#[derive(Default)]
pub(in crate::ui) struct GuideWindows {
    /// The guide under the pointer when the right button went down, for its menu.
    pub menu: Option<usize>,
    /// The guide whose window is open.
    pub open: Option<usize>,
}

impl GuideWindows {
    /// The right-click menu of a guide.
    pub(super) fn menu_items(&mut self, work: &mut Work, view2d: &mut View2dState, ui: &mut egui::Ui, i: usize) {
        let Some(g) = work.doc.guides.get(i).copied() else { return };
        ui.set_min_width(220.0);
        if crate::ui::worded_button(ui, true, Icon::Edit, tr("Guide properties...")).clicked() {
            self.open_window(work, view2d, i);
            ui.close();
        }
        let (icon, label) = if g.locked { (Icon::Unlocked, tr("Unlock guide")) } else { (Icon::Locked, tr("Lock guide")) };
        if crate::ui::worded_button(ui, true, icon, label).clicked() {
            work.checkpoint();
            work.doc.guides[i].locked = !g.locked;
            ui.close();
        }
        if crate::ui::worded_button(ui, true, Icon::Delete, tr("Delete guide")).clicked() {
            self.delete(work, i);
            ui.close();
        }
        ui.separator();
        if crate::ui::worded_button(ui, true, Icon::Trash, tr("Remove All Guides")).clicked() {
            work.checkpoint();
            work.doc.guides.clear();
            self.open = None;
            ui.close();
        }
    }

    pub(in crate::ui) fn window(&mut self, work: &mut Work, layout: &WindowLayout, ctx: &egui::Context) {
        let Some(i) = self.open else { return };
        let Some(mut g) = work.doc.guides.get(i).copied() else {
            self.open = None;
            return;
        };
        let unit = work.doc.job.unit();
        let zero = work.doc.job.origin();
        let mut open = true;
        let (mut close, mut delete) = (false, false);
        dialog::tool_window_at(tr("Guide"), "guide-properties", &mut open, Align2::RIGHT_TOP, layout.beside_card(ctx))
            .default_width(260.0)
            .show_fitting(ctx, |ui| {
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
            self.delete(work, i);
            return;
        }
        if let Some(slot) = work.doc.guides.get_mut(i) {
            *slot = g;
        }
        if !open || close {
            self.open = None;
        }
    }

    /// Opens guide `i`'s window. What it changes can be undone in one step.
    pub(super) fn open_window(&mut self, work: &mut Work, view2d: &mut View2dState, i: usize) {
        if i < work.doc.guides.len() {
            work.checkpoint();
            view2d.guides_shown = true;
            self.open = Some(i);
        }
    }

    /// A new upright guide through the job's zero, and its window to place it.
    pub(in crate::ui) fn add(&mut self, work: &mut Work, view2d: &mut View2dState) {
        work.checkpoint();
        let zero = work.doc.job.origin();
        let mut g = Guide::straight(true, zero[0]);
        g.pivot = zero[1];
        work.doc.guides.push(g);
        view2d.guides_shown = true;
        self.open = Some(work.doc.guides.len() - 1);
    }

    fn delete(&mut self, work: &mut Work, i: usize) {
        if i < work.doc.guides.len() {
            work.checkpoint();
            work.doc.guides.remove(i);
            self.open = None;
            work.notices.status = tr("Guide deleted.").into();
        }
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
        ui.label(RichText::new(tr("Through the point")).size(12.0).color(MUTED()));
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
