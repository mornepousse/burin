//! The Edit menu and its sub menus, and the selections only it makes.

use super::entry;
use super::scrolling_menu;
use crate::formula::DOCUMENT_VARIABLES_COMMAND;
use crate::i18n::tr;
use crate::ui::app::*;
use crate::ui::drawing::edit::{arranging, text_to_curves};
use crate::ui::drawing::selection_edit::groups;
use crate::ui::drawing::types::Edge;
use crate::ui::drawing::{bulk, selection_edit};
use crate::ui::faces;
use crate::ui::keys::{Action, Keys};
use egui::Ui;

impl App {
    pub(in crate::ui) fn edit_menu(&mut self, ui: &mut Ui) {
        let some = !self.work.selection.shapes.is_empty();
        self.edit_clipboard_items(ui, some);
        ui.separator();
        scrolling_menu(ui, tr("Selection"), |ui| selection_menu(&mut self.work, &self.help.keys, ui, some));
        scrolling_menu(ui, tr("Align Selected Objects"), |ui| self.align_menu(ui, some));
        ui.separator();
        self.edit_group_items(ui);
        ui.separator();
        self.edit_tool_items(ui);
        ui.separator();
        self.edit_job_items(ui, some);
        ui.separator();
        self.edit_misc_items(ui);
    }

    /// Undo, redo, cut, copy, paste and delete.
    fn edit_clipboard_items(&mut self, ui: &mut Ui, some: bool) {
        let keys = self.help.keys;
        if entry(ui, "Undo", !self.work.undo.is_empty(), Some(keys.text(Action::Undo))) {
            self.do_undo();
        }
        if entry(ui, "Redo", !self.work.redo.is_empty(), Some(keys.text(Action::Redo))) {
            self.do_redo();
        }
        ui.separator();
        if entry(ui, "Cut", some, Some(keys.text(Action::Cut))) {
            self.clipboard.copy_selected(&self.work);
            self.work.delete_selected();
        }
        if entry(ui, "Copy", some, Some(keys.text(Action::Copy))) {
            self.clipboard.copy_selected(&self.work);
        }
        if entry(ui, "Paste", self.clipboard.held() > 0, Some(keys.text(Action::Paste))) {
            self.clipboard.paste(&mut self.work);
        }
        if entry(ui, "Delete", some, Some(keys.text(Action::Delete))) {
            self.work.delete_selected();
        }
    }

    /// The Align Selected Objects sub menu.
    fn align_menu(&mut self, ui: &mut Ui, some: bool) {
        let keys = self.help.keys;
        if entry(ui, "Center In Material", some, Some(keys.text(Action::CentreOnMaterial))) {
            selection_edit::align_selected(&mut self.work, Some(0), Some(0));
        }
        if entry(ui, "Center Horizontally In Material", some, None) {
            selection_edit::align_selected(&mut self.work, Some(0), None);
        }
        if entry(ui, "Center Vertically In Material", some, None) {
            selection_edit::align_selected(&mut self.work, None, Some(0));
        }
        ui.separator();
        // With Shift, the others move as one block instead of each on its own.
        let together = ui.input(|i| i.modifiers.shift);
        if entry(ui, "Center", some, None) {
            arranging::align_to_last_center_as(&mut self.work, true, true, together);
        }
        for (label, edge) in [("Left", Edge::Left), ("Right", Edge::Right), ("Top", Edge::Top), ("Bottom", Edge::Bottom)] {
            if entry(ui, label, some, None) {
                arranging::align_to_last_edge_as(&mut self.work, edge, true, together);
            }
        }
        if entry(ui, "Center Horizontally", some, None) {
            arranging::align_to_last_center_as(&mut self.work, true, false, together);
        }
        if entry(ui, "Center Vertically", some, None) {
            arranging::align_to_last_center_as(&mut self.work, false, true, together);
        }
        for (label, edge) in
            [("Left To Right", Edge::Right), ("Right To Left", Edge::Left), ("Top To Bottom", Edge::Bottom), ("Bottom To Top", Edge::Top)]
        {
            if entry(ui, label, some, None) {
                arranging::align_to_last_edge_as(&mut self.work, edge, false, together);
            }
        }
        ui.separator();
        if entry(ui, "Alignment Tools", true, Some(keys.text(Action::AlignForm))) {
            self.drawing.in_hand.start_xform(&self.work, &mut self.layout, Xform::Align);
        }
    }

    /// Group and ungroup, text to curves, and the Pieces sub menu.
    fn edit_group_items(&mut self, ui: &mut Ui) {
        let keys = self.help.keys;
        if entry(ui, "Group", self.work.selection.shapes.len() > 1, Some(keys.text(Action::Group))) {
            groups::group_selected(&mut self.work, &mut self.drawing.rules);
        }
        let apart = groups::can_ungroup(&self.work);
        let ungroup_tip = format!(
            "{}\n{}",
            keys.text(Action::Ungroup),
            tf!("Each shape goes back on its own layer. {}: they stay on the group's layer.", keys.text(Action::UngroupStay))
        );
        if entry(ui, "Ungroup", apart, Some(ungroup_tip)) {
            groups::ungroup_selected(&mut self.work, &mut self.drawing.rules);
        }
        if entry(ui, "Ungroup All Levels", apart, Some(keys.text(Action::UngroupAll))) {
            groups::ungroup_with(&mut self.work, &mut self.drawing.rules, true, true);
        }
        let has_text = self.work.chosen_vectors().any(|v| v.prim().is_text());
        if entry(
            ui,
            "Convert Text to Curves",
            has_text,
            Some(format!("\n{}", tr("Letters become shapes whose points can be edited; the text can no longer be retyped."))),
        ) {
            text_to_curves::text_to_curves(&mut self.work);
        }
        scrolling_menu(ui, tr("Pieces"), |ui| {
            let in_piece = groups::selection_in_piece(&self.work);
            if entry(ui, "Make Piece", groups::can_make_piece(&self.work), Some(keys.text(Action::MakePiece))) {
                groups::make_piece(&mut self.work, &mut self.drawing.rules);
            }
            if entry(ui, "Select Piece", in_piece, Some(keys.text(Action::SelectPiece))) {
                groups::select_piece(&mut self.work);
            }
            ui.checkbox(&mut self.work.selection.adjust_piece, tr("Adjust Alone")).on_hover_text(keys.text(Action::AdjustPiece));
            if entry(ui, "Release Piece", in_piece, Some(keys.text(Action::ReleasePiece))) {
                groups::release_piece(&mut self.work);
            }
        });
    }

    /// The tools that work on the shapes: join, plates, smooth, nest, modify several, constraints.
    fn edit_tool_items(&mut self, ui: &mut Ui) {
        let keys = self.help.keys;
        if entry(ui, "Join Vectors", true, Some(keys.text(Action::JoinForm))) {
            self.drawing.in_hand.start_xform(&self.work, &mut self.layout, Xform::Join);
        }
        if entry(ui, "Plates from Data...", !self.work.selection.shapes.is_empty(), None) {
            self.shape_windows.open_plates(&mut self.work);
        }
        if entry(ui, "Box Maker...", true, None) {
            self.shape_windows.open_box_maker(&self.work.doc);
        }
        if entry(ui, "Butterfly Keys...", !self.work.selection.shapes.is_empty(), None) {
            self.shape_windows.open_keys(&mut self.work);
        }
        if entry(ui, "Smooth Shapes...", true, None) {
            self.shape_windows.curve_fit.open_curve_fit(&mut self.layout);
        }
        if entry(ui, "Nest Selected Objects", true, None) {
            self.drawing.in_hand.start_xform(&self.work, &mut self.layout, Xform::Nest);
        }
        if entry(ui, "Modify Several Shapes...", true, None) {
            self.drawing.in_hand.start_xform(&self.work, &mut self.layout, Xform::Bulk);
        }
        if entry(ui, "Drawing Constraints...", true, None) {
            self.layout.left_tab = LeftTab::Drawing;
            self.drawing.start_constraint_form(&self.work, &mut self.layout);
        }
    }

    /// The job: stock, the two faces, and the zero.
    fn edit_job_items(&mut self, ui: &mut Ui, some: bool) {
        if entry(ui, "Stock & origin...", true, None) {
            self.open_job_setup();
        }
        if entry(
            ui,
            "Swap the two faces",
            self.work.doc.job.two_sided,
            Some(format!("\n{}", tr("What is on the top goes to the bottom, and the other way round."))),
        ) {
            faces::swap_faces(&mut self.work, &mut self.model3d);
        }
        if entry(ui, "Copy to the other face", self.work.doc.job.two_sided && some, None) {
            faces::copy_to_other_face(&mut self.work);
        }
        if entry(ui, "Move X/Y Zero...", true, None) {
            self.drawing.in_hand.start_xform(&self.work, &mut self.layout, Xform::Move);
            if let LeftForm::Xform(f) = &mut self.drawing.in_hand.form {
                f.zero_only = true;
            }
        }
    }

    /// Notes, variables, snapping and preferences.
    fn edit_misc_items(&mut self, ui: &mut Ui) {
        if entry(ui, "Notes", true, None) {
            self.files.notes_open = true;
        }
        let variables = ui.push_id(DOCUMENT_VARIABLES_COMMAND, |ui| entry(ui, "Document Variables...", true, None)).inner;
        if variables {
            self.shape_windows.open_variables(&self.work.doc);
        }
        if entry(ui, "Copy with Variables", !self.work.selection.shapes.is_empty(), None) {
            self.shape_windows.open_var_copy(&mut self.work);
        }
        scrolling_menu(ui, tr("Snap Options"), |ui| {
            ui.checkbox(&mut self.drawing.view2d.snap, tr("Snap to Grid"));
            ui.checkbox(&mut self.drawing.view2d.snap_shapes, tr("Snap to Shapes"))
                .on_hover_text(tr("Hold Alt to turn it off for a moment."));
        });
        if entry(ui, "Preferences...", true, None) {
            self.help.prefs.open = true;
        }
    }
}

/// The Selection sub menu.
fn selection_menu(work: &mut Work, keys: &Keys, ui: &mut Ui, some: bool) {
    if entry(ui, "Select All", true, Some(keys.text(Action::SelectAll))) {
        work.select_all();
    }
    if entry(ui, "Select All Open Vectors", true, None) {
        bulk::select_open(work);
    }
    if entry(ui, "Select All Duplicate Vectors", true, None) {
        bulk::select_duplicates(work);
    }
    let adding = ui.input(|i| i.modifiers.shift);
    if entry(ui, "Select All Vectors On Current Layer", true, None) {
        bulk::select_on_active_layer(work, adding);
    }
    if entry(ui, "Select Similar", some, Some(keys.text(Action::SelectSimilar))) {
        let tol = work.doc.job.similar_tolerance();
        bulk::select_similar(work, tol);
    }
    if entry(ui, "Unselect All", some, None) {
        work.selection.shapes.clear();
        work.selection.handles_on = None;
    }
    ui.add_enabled(false, egui::Button::new(tr("Vector Selector...")))
        .on_disabled_hover_text(tr("It opens from the Selector button of a toolpath's form."));
}
