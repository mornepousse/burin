//! Groups and pieces: making them from the selection, and releasing them.

use crate::ui::app::*;

impl App {
    pub(crate) fn group_selected(&mut self) {
        self.drawing.rules.keep(&mut self.work, group_chosen);
    }

    /// Makes a piece of the selection. Groups in it come apart first, so each shape can be chosen.
    pub(crate) fn make_piece(&mut self) {
        if !self.can_make_piece() {
            self.work.notices.status = crate::i18n::tr("Select two or more shapes, or a group, to make a piece.").into();
            return;
        }
        self.drawing.rules.keep(&mut self.work, |work| {
            work.checkpoint();
            work.doc.make_piece(&mut work.selection.shapes);
            let count = work.selection.shapes.len();
            work.notices.status = tf!("Made a piece of {count} shapes: each can be selected alone, and they move together.");
        });
    }

    pub(crate) fn can_make_piece(&self) -> bool {
        self.work.selection.shapes.len() >= 2 || self.work.chosen_vectors().any(|v| v.is_group())
    }

    pub(crate) fn selection_in_piece(&self) -> bool {
        self.work.chosen_vectors().any(|v| v.piece.is_some())
    }

    /// The shapes stay as they are, but no longer move together.
    pub(crate) fn release_piece(&mut self) {
        if !self.selection_in_piece() {
            return;
        }
        self.work.checkpoint();
        self.work.doc.vectors.release_pieces(&self.work.selection.shapes);
        self.work.selection.adjust_piece = false;
    }

    pub(crate) fn select_piece(&mut self) {
        self.work.selection.shapes = self.work.doc.vectors.with_their_pieces(&self.work.selection.shapes);
    }

    /// Whether something selected can be taken apart.
    pub(crate) fn can_ungroup(&self) -> bool {
        self.work.chosen_vectors().any(|v| v.is_group() || v.paths.len() > 1)
    }

    /// Takes the selected groups apart by one level, each shape back on its own layer.
    pub(crate) fn ungroup_selected(&mut self) {
        self.ungroup_with(false, true);
    }

    /// `deep` takes apart the groups inside as well. Without `own_layers` everything stays on the
    /// layer the group was on.
    pub(crate) fn ungroup_with(&mut self, deep: bool, own_layers: bool) {
        self.drawing.rules.keep(&mut self.work, |work| ungroup(work, deep, own_layers));
    }
}

/// Puts these shapes in a new group, which ends up selected.
pub(in crate::ui::drawing) fn group_now(work: &mut Work, chosen: Vec<u64>) {
    work.selection.shapes = vec![work.doc.shape_groups_mut().make(&chosen)];
}

fn group_chosen(work: &mut Work) {
    let chosen: Vec<u64> = work.selection.shapes.iter().copied().filter(|id| work.doc.vectors.iter().any(|v| v.id == *id)).collect();
    if chosen.len() < 2 {
        work.notices.status = crate::i18n::tr("Select two or more shapes to group.").into();
        return;
    }
    work.checkpoint();
    group_now(work, chosen);
}

fn ungroup(work: &mut Work, deep: bool, own_layers: bool) {
    let chosen: Vec<u64> = work.chosen_vectors().filter(|v| v.is_group() || v.paths.len() > 1).map(|v| v.id).collect();
    if chosen.is_empty() {
        work.notices.status = crate::i18n::tr("Select a group to ungroup.").into();
        return;
    }
    work.checkpoint();
    work.doc.shape_groups_mut().take_apart(&mut work.selection.shapes, &chosen, deep, own_layers);
}
