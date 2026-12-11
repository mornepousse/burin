//! The keys that change the drawing or the project: groups, pieces, mirrors, delete, undo, files, clipboard.

use super::*;
use crate::ui::drawing::constraints::RulesState;
use crate::ui::drawing::edit::arranging;
use crate::ui::drawing::nodes::picks;
use crate::ui::drawing::selection_edit::groups;
use crate::ui::drawing::{bulk, nodes};
use crate::ui::keys::Action;
use crate::ui::shortcuts::arrows;
use egui::Key;

impl Clipboard {
    pub(super) fn clipboard_keys(&mut self, work: &mut Work, layout: &mut WindowLayout, k: &KeyPress) {
        if k.fired(Action::Copy) {
            self.copy_selected(work);
        }
        if k.fired(Action::Cut) {
            self.copy_selected(work);
            work.delete_selected();
        }
        if k.fired(Action::Paste) {
            let text = k.ctx.input(|i| i.events.iter().find_map(|e| if let egui::Event::Paste(t) = e { Some(t.clone()) } else { None }));
            self.paste_from(work, layout, text);
        }
    }
}

impl App {
    pub(super) fn delete_keys(&mut self, k: &KeyPress) {
        if (k.fired(Action::Delete) || k.fired(Action::DeleteAgain))
            && self.drawing.in_hand.tool == Tool2::Nodes
            && !picks::live_picked_nodes(&self.work).is_empty()
        {
            // With the node tool and points picked, Delete takes the points, not the shape.
            nodes::delete_picked_nodes(&mut self.work);
        } else if k.fired(Action::Delete) || k.fired(Action::DeleteAgain) {
            // A chosen rule goes first, and the shapes stay; with no shape chosen, the component goes.
            match self
                .drawing
                .rules
                .selected
                .filter(|_| matches!(&self.drawing.in_hand.form, LeftForm::Xform(f) if f.kind == Xform::Constraints))
            {
                Some(i) => self.drawing.rules.remove_rule(&mut self.work, i),
                None if arrows::component_list_in_use(&self.layout, &self.work) => self.model3d.delete_component(&mut self.work),
                None if self.drawing.delete_picture(&mut self.work) => {}
                None => self.work.delete_selected(),
            }
        }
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
            self.files.dialog_save(&mut self.work, false);
        }
        if k.fired(Action::SaveAs) {
            self.files.dialog_save(&mut self.work, true);
        }
        if k.fired(Action::Open) {
            self.leave_for(Leave::Open);
        }
        if k.fired(Action::New) {
            self.leave_for(Leave::New);
        }
    }

    pub(super) fn import_keys(&mut self, k: &KeyPress) {
        if k.fired(Action::Import) {
            self.dialog_import();
        }
        if k.fired(Action::IncrementSave) {
            self.files.increment_and_save(&mut self.work);
        }
    }
}

/// Group, and the four ways to ungroup.
pub(super) fn group_keys(work: &mut Work, rules: &mut RulesState, k: &KeyPress) {
    if k.fired(Action::Group) {
        groups::group_selected(work, rules);
    }
    // All the levels or one, and everything back on its own layer or staying on the group's.
    for (action, deep, own_layers) in [
        (Action::Ungroup, false, true),
        (Action::UngroupAll, true, true),
        (Action::UngroupStay, false, false),
        (Action::UngroupAllStay, true, false),
    ] {
        if k.fired(action) {
            groups::ungroup_with(work, rules, deep, own_layers);
        }
    }
}

/// Making, choosing, adjusting and releasing a piece.
pub(super) fn piece_keys(work: &mut Work, rules: &mut RulesState, k: &KeyPress) {
    if k.fired(Action::MakePiece) {
        groups::make_piece(work, rules);
    }
    if k.fired(Action::SelectPiece) && groups::selection_in_piece(work) {
        groups::select_piece(work);
    }
    if k.fired(Action::AdjustPiece) && (groups::selection_in_piece(work) || work.selection.adjust_piece) {
        work.selection.adjust_piece = !work.selection.adjust_piece;
    }
    if k.fired(Action::ReleasePiece) {
        groups::release_piece(work);
    }
}

/// Mirroring and the quarter turns: these belong to the select tool, with nothing being drawn or dragged.
pub(super) fn mirror_and_turn_keys(drawing: &DrawingBoard, work: &mut Work, k: &KeyPress) {
    if drawing.in_hand.tool != Tool2::Select
        || !matches!(drawing.in_hand.form, LeftForm::None)
        || !matches!(drawing.view2d.drag, crate::ui::drawing::types::Drag::None)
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
            arranging::mirror(work, across, None, about_job, copy);
        }
    }
    if k.fired(Action::TurnLeft) {
        arranging::turn_selected(work, 45.0);
    }
    if k.fired(Action::TurnRight) {
        arranging::turn_selected(work, -45.0);
    }
}

/// Escape backs out of the tool in hand, Enter finishes a line. True when nothing after it should be tried.
pub(super) fn escape_and_enter_keys(drawing: &mut DrawingBoard, work: &mut Work, k: &KeyPress) -> bool {
    if k.pressed(Key::Escape) && drawing.rules.dim.edit.is_some() {
        // The dimension's box answers Escape itself: the tool behind it stays.
    } else if k.pressed(Key::Escape) && drawing.in_hand.tool == Tool2::Pencil {
        // Escape drops a line being drawn, then leaves the pencil.
        if drawing.pencil.stroke.is_empty() {
            drawing.in_hand.tool = Tool2::Select;
        } else {
            drawing.pencil.stroke.clear();
        }
        return true;
    }
    if k.pressed(Key::Escape) && drawing.in_hand.tool == Tool2::Measure && drawing.measure.pending {
        // A measure begun is dropped first; the next Escape leaves the tool.
        drawing.measure.line = None;
        drawing.measure.pending = false;
        drawing.measure.press = None;
    } else if k.pressed(Key::Escape) {
        // Only the select tool's own Escape drops the selection: anywhere else it just ends that tool.
        if drawing.in_hand.tool == Tool2::Select && matches!(drawing.in_hand.form, LeftForm::None) {
            work.selection.shapes.clear();
        }
        if let LeftForm::Draw(f) = &mut drawing.in_hand.form {
            f.points.clear();
        }
        drawing.rules.picks.clear();
        drawing.in_hand.close_form();
        drawing.in_hand.tool = Tool2::Select;
        work.selection.handles_on = None;
    }
    if k.pressed(Key::Enter) && matches!(&drawing.in_hand.form, LeftForm::Draw(f) if !f.points.is_empty()) {
        drawing.in_hand.finish_line(work, false);
    }
    false
}
