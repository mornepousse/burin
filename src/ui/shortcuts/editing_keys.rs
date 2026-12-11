//! The keys that change the drawing or the project: groups, pieces, mirrors, delete, undo, files, clipboard.

use super::*;
use crate::ui::keys::Action;
use egui::Key;

impl App {
    /// Group, and the four ways to ungroup.
    pub(super) fn group_keys(&mut self, k: &KeyPress) {
        if k.fired(Action::Group) {
            self.group_selected();
        }
        // All the levels or one, and everything back on its own layer or staying on the group's.
        for (action, deep, own_layers) in [
            (Action::Ungroup, false, true),
            (Action::UngroupAll, true, true),
            (Action::UngroupStay, false, false),
            (Action::UngroupAllStay, true, false),
        ] {
            if k.fired(action) {
                self.ungroup_with(deep, own_layers);
            }
        }
    }

    /// Making, choosing, adjusting and releasing a piece.
    pub(super) fn piece_keys(&mut self, k: &KeyPress) {
        if k.fired(Action::MakePiece) {
            self.make_piece();
        }
        if k.fired(Action::SelectPiece) && self.selection_in_piece() {
            self.select_piece();
        }
        if k.fired(Action::AdjustPiece) && (self.selection_in_piece() || self.work.selection.adjust_piece) {
            self.work.selection.adjust_piece = !self.work.selection.adjust_piece;
        }
        if k.fired(Action::ReleasePiece) {
            self.release_piece();
        }
    }

    /// Mirroring and the quarter turns: these belong to the select tool, with nothing being drawn or dragged.
    pub(super) fn mirror_and_turn_keys(&mut self, k: &KeyPress) {
        if self.drawing.tool != Tool2::Select
            || !matches!(self.drawing.left, LeftForm::None)
            || !matches!(self.drawing.view2d.drag, crate::ui::drawing::types::Drag::None)
        {
            return;
        }
        for (action, across, about_job, copy) in [
            (Action::MirrorX, true, false, false),
            (Action::MirrorXJob, true, true, false),
            (Action::MirrorXCopy, true, false, true),
            (Action::MirrorXJobCopy, true, true, true),
            (Action::MirrorY, false, false, false),
            (Action::MirrorYJob, false, true, false),
            (Action::MirrorYCopy, false, false, true),
            (Action::MirrorYJobCopy, false, true, true),
        ] {
            if k.fired(action) {
                self.mirror(across, None, about_job, copy);
            }
        }
        if k.fired(Action::TurnLeft) {
            self.turn_selected(45.0);
        }
        if k.fired(Action::TurnRight) {
            self.turn_selected(-45.0);
        }
    }

    pub(super) fn delete_keys(&mut self, k: &KeyPress) {
        if (k.fired(Action::Delete) || k.fired(Action::DeleteAgain))
            && self.drawing.tool == Tool2::Nodes
            && !self.live_picked_nodes().is_empty()
        {
            // With the node tool and points picked, Delete takes the points, not the shape.
            self.delete_picked_nodes();
        } else if k.fired(Action::Delete) || k.fired(Action::DeleteAgain) {
            // A chosen rule goes first, and the shapes stay; with no shape chosen, the component goes.
            match self.drawing.rules.selected.filter(|_| matches!(&self.drawing.left, LeftForm::Xform(f) if f.kind == Xform::Constraints)) {
                Some(i) => self.remove_rule(i),
                None if self.component_list_in_use() => self.delete_component(),
                None if self.delete_picture() => {}
                None => self.work.delete_selected(),
            }
        }
    }

    /// Escape backs out of the tool in hand, Enter finishes a line. True when nothing after it should be tried.
    pub(super) fn escape_and_enter_keys(&mut self, k: &KeyPress) -> bool {
        if k.pressed(Key::Escape) && self.drawing.dim.edit.is_some() {
            // The dimension's box answers Escape itself: the tool behind it stays.
        } else if k.pressed(Key::Escape) && self.drawing.tool == Tool2::Pencil {
            // Escape drops a line being drawn, then leaves the pencil.
            if self.drawing.pencil.stroke.is_empty() {
                self.drawing.tool = Tool2::Select;
            } else {
                self.drawing.pencil.stroke.clear();
            }
            return true;
        }
        if k.pressed(Key::Escape) && self.drawing.tool == Tool2::Measure && self.drawing.measure.pending {
            // A measure begun is dropped first; the next Escape leaves the tool.
            self.drawing.measure.line = None;
            self.drawing.measure.pending = false;
            self.drawing.measure.press = None;
        } else if k.pressed(Key::Escape) {
            // Only the select tool's own Escape drops the selection: anywhere else it just ends that tool.
            if self.drawing.tool == Tool2::Select && matches!(self.drawing.left, LeftForm::None) {
                self.work.selection.shapes.clear();
            }
            if let LeftForm::Draw(f) = &mut self.drawing.left {
                f.points.clear();
            }
            self.drawing.rules.picks.clear();
            self.drawing.close_form();
            self.drawing.tool = Tool2::Select;
            self.work.selection.handles_on = None;
        }
        if k.pressed(Key::Enter) && matches!(&self.drawing.left, LeftForm::Draw(f) if !f.points.is_empty()) {
            self.finish_line(false);
        }
        false
    }

    pub(super) fn history_and_selection_keys(&mut self, k: &KeyPress) {
        if k.fired(Action::Undo) {
            self.do_undo();
        }
        if k.fired(Action::Redo) || k.fired(Action::RedoAgain) {
            self.do_redo();
        }
        if k.fired(Action::SelectAll) {
            self.work.select_all();
        }
        if k.fired(Action::SelectSimilar) {
            let tol = self.work.doc.job.similar_tolerance();
            self.select_similar(tol);
        }
    }

    pub(super) fn file_keys(&mut self, k: &KeyPress) {
        if k.fired(Action::Save) {
            self.dialog_save(false);
        }
        if k.fired(Action::SaveAs) {
            self.dialog_save(true);
        }
        if k.fired(Action::Open) {
            self.leave_for(Leave::Open);
        }
        if k.fired(Action::New) {
            self.leave_for(Leave::New);
        }
    }

    pub(super) fn clipboard_keys(&mut self, k: &KeyPress) {
        if k.fired(Action::Copy) {
            self.copy_selected();
        }
        if k.fired(Action::Cut) {
            self.copy_selected();
            self.work.delete_selected();
        }
        if k.fired(Action::Paste) {
            let text = k.ctx.input(|i| i.events.iter().find_map(|e| if let egui::Event::Paste(t) = e { Some(t.clone()) } else { None }));
            self.paste_from(text);
        }
    }

    pub(super) fn import_keys(&mut self, k: &KeyPress) {
        if k.fired(Action::Import) {
            self.dialog_import();
        }
        if k.fired(Action::IncrementSave) {
            self.increment_and_save();
        }
    }
}
