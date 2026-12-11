//! The keys that change the drawing or the project: groups, pieces, mirrors, delete, undo, files, clipboard.

use super::*;
use crate::ui::drawing::bulk;
use crate::ui::drawing::edit::arranging;
use crate::ui::drawing::nodes;
use crate::ui::drawing::nodes::picks;
use crate::ui::drawing::pictures;
use crate::ui::drawing::selection_edit::groups;
use crate::ui::keys::Action;
use egui::Key;

impl App {
    /// Group, and the four ways to ungroup.
    pub(super) fn group_keys(&mut self, k: &KeyPress) {
        if k.fired(Action::Group) {
            groups::group_selected(&mut self.work, &mut self.drawing.rules);
        }
        // All the levels or one, and everything back on its own layer or staying on the group's.
        for (action, deep, own_layers) in [
            (Action::Ungroup, false, true),
            (Action::UngroupAll, true, true),
            (Action::UngroupStay, false, false),
            (Action::UngroupAllStay, true, false),
        ] {
            if k.fired(action) {
                groups::ungroup_with(&mut self.work, &mut self.drawing.rules, deep, own_layers);
            }
        }
    }

    /// Making, choosing, adjusting and releasing a piece.
    pub(super) fn piece_keys(&mut self, k: &KeyPress) {
        if k.fired(Action::MakePiece) {
            groups::make_piece(&mut self.work, &mut self.drawing.rules);
        }
        if k.fired(Action::SelectPiece) && groups::selection_in_piece(&self.work) {
            groups::select_piece(&mut self.work);
        }
        if k.fired(Action::AdjustPiece) && (groups::selection_in_piece(&self.work) || self.work.selection.adjust_piece) {
            self.work.selection.adjust_piece = !self.work.selection.adjust_piece;
        }
        if k.fired(Action::ReleasePiece) {
            groups::release_piece(&mut self.work);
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
                arranging::mirror(&mut self.work, across, None, about_job, copy);
            }
        }
        if k.fired(Action::TurnLeft) {
            arranging::turn_selected(&mut self.work, 45.0);
        }
        if k.fired(Action::TurnRight) {
            arranging::turn_selected(&mut self.work, -45.0);
        }
    }

    pub(super) fn delete_keys(&mut self, k: &KeyPress) {
        if (k.fired(Action::Delete) || k.fired(Action::DeleteAgain))
            && self.drawing.tool == Tool2::Nodes
            && !picks::live_picked_nodes(&self.work).is_empty()
        {
            // With the node tool and points picked, Delete takes the points, not the shape.
            nodes::delete_picked_nodes(&mut self.work);
        } else if k.fired(Action::Delete) || k.fired(Action::DeleteAgain) {
            // A chosen rule goes first, and the shapes stay; with no shape chosen, the component goes.
            match self.drawing.rules.selected.filter(|_| matches!(&self.drawing.left, LeftForm::Xform(f) if f.kind == Xform::Constraints)) {
                Some(i) => self.drawing.rules.remove_rule(&mut self.work, i),
                None if self.component_list_in_use() => self.model3d.delete_component(&mut self.work),
                None if pictures::delete_picture(&mut self.drawing, &mut self.work, &self.layout.shown) => {}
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
            self.drawing.finish_line(&mut self.work, false);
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
            bulk::select_similar(&mut self.work, tol);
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
            self.clipboard.copy_selected(&self.work);
        }
        if k.fired(Action::Cut) {
            self.clipboard.copy_selected(&self.work);
            self.work.delete_selected();
        }
        if k.fired(Action::Paste) {
            let text = k.ctx.input(|i| i.events.iter().find_map(|e| if let egui::Event::Paste(t) = e { Some(t.clone()) } else { None }));
            self.clipboard.paste_from(&mut self.work, &mut self.layout, text);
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
