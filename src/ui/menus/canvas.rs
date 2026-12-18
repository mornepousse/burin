//! The right-click menu of the drawing.

use super::{action_row, entry, pictured_row, MENU_WIDTH};
use crate::i18n::tr;
use crate::ui::app::*;
use crate::ui::drawing::draw_forms;
use crate::ui::drawing::edit::text_to_curves;
use crate::ui::faces;
use crate::ui::icons::Icon;
use crate::ui::keys::Action;
use egui::Ui;

impl App {
    /// The right-click menu of the drawing: what the chosen shapes can do, each with its key.
    pub(in crate::ui) fn canvas_menu(&mut self, ui: &mut Ui) {
        let some = !self.work.selection.shapes.is_empty();
        ui.set_min_width(MENU_WIDTH);
        // Two ends of lines picked with the node tool: the ways to join them come first.
        if self.drawing.in_hand.tool.ends_to_join(&self.work).is_some() {
            for (how, icon, label) in crate::ui::drawing::nodes::joints() {
                if pictured_row(ui, icon, label, "", true) {
                    self.drawing.in_hand.tool.join_ends(&mut self.work, &mut self.drawing.rules, how);
                }
            }
            ui.separator();
        }
        let chosen = shape_rows(ui, &self.work, self.drawing.in_hand.tool, self.clipboard.held() > 0, &self.help.keys);
        if some && self.work.doc.layers.len() > 1 {
            ui.separator();
            layer_menu(ui, &mut self.work);
        }
        let mut to_other = false;
        if self.work.doc.job.two_sided {
            to_other = pictured_row(ui, Icon::SideBottom, tr("Copy to the other face"), "", some);
        }
        let mut convert = false;
        if self.work.chosen_vectors().any(|v| v.prim().is_text()) {
            ui.separator();
            convert = entry(ui, "Convert Text to Curves", true, None);
        }
        if to_other {
            faces::copy_to_other_face(&mut self.work);
        }
        if convert {
            text_to_curves::text_to_curves(&mut self.work);
        }
        if let Some(action) = chosen {
            self.help.palette.action = Some(action);
            ui.ctx().request_repaint();
        }
    }
}

/// The menu that puts the chosen shapes on another layer (the person's ask): each layer by name,
/// the one they share ticked; a locked layer can't take them.
fn layer_menu(ui: &mut Ui, work: &mut Work) {
    let shared = work.shared_layer();
    let mut picked = None;
    super::scrolling_menu(ui, tr("Move to Layer"), |ui| {
        for (i, layer) in work.doc.layers.iter().enumerate() {
            let row = ui.add_enabled(!layer.locked, egui::Button::selectable(shared == Some(i), &layer.name));
            if row.clicked() {
                picked = Some(i);
                ui.close();
            }
        }
    });
    if let Some(l) = picked.filter(|l| Some(*l) != shared) {
        work.checkpoint();
        work.put_selected_on_layer(l);
    }
}

/// The rows of what can be done to the shapes chosen, or to the part of a line picked with the
/// node tool (`tool`); `pasting` when something is there to paste. The action chosen, if any.
fn shape_rows(ui: &mut Ui, work: &Work, tool: Tool2, pasting: bool, keys: &crate::ui::keys::Keys) -> Option<Action> {
    let some = !work.selection.shapes.is_empty();
    let many = work.selection.shapes.len() >= 2;
    let mut chosen = None;
    // The part of a line between the points picked with the node tool.
    let part = (tool == Tool2::Nodes).then(|| tool.can_change_part(work));
    let mut row = |ui: &mut Ui, icon: Icon, action: Action, enabled: bool| {
        if action_row(ui, keys, icon, action, enabled) {
            chosen = Some(action);
        }
    };
    if let Some(can) = part {
        row(ui, Icon::Arc, Action::ArcPart, can);
        row(ui, Icon::Smooth, Action::SmoothPart, can);
        ui.separator();
    }
    row(ui, Icon::Cut, Action::Cut, some);
    row(ui, Icon::Copy, Action::Copy, some);
    row(ui, Icon::Paste, Action::Paste, pasting);
    row(ui, Icon::Delete, Action::Delete, some);
    ui.separator();
    row(ui, Icon::SelectAll, Action::SelectAll, !work.doc.vectors.is_empty());
    row(ui, Icon::Similar, Action::SelectSimilar, some);
    row(ui, Icon::Edit, Action::EditShape, draw_forms::selected_shape_tool(work).is_some());
    row(ui, Icon::Smooth, Action::SmoothShapes, some);
    ui.separator();
    row(ui, Icon::Group, Action::Group, many);
    row(ui, Icon::Ungroup, Action::Ungroup, some);
    row(ui, Icon::MakePiece, Action::MakePiece, some);
    ui.separator();
    row(ui, Icon::Move, Action::MoveForm, some);
    row(ui, Icon::Scale, Action::SizeForm, some);
    row(ui, Icon::Rotate, Action::RotateForm, some);
    row(ui, Icon::FlipAroundY, Action::MirrorX, some);
    row(ui, Icon::FlipAroundX, Action::MirrorY, some);
    row(ui, Icon::Rotate, Action::TurnLeft, some);
    row(ui, Icon::Rotate, Action::TurnRight, some);
    chosen
}
