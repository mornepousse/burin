//! Groups and pieces: making them from the selection, and releasing them.

use crate::ui::app::*;
use crate::ui::drawing::constraints::RulesState;

pub(in crate::ui) fn group_selected(work: &mut Work, rules: &mut RulesState) {
    rules.keep(work, group_chosen);
}

/// Makes a piece of the selection. Groups in it come apart first, so each shape can be chosen.
pub(in crate::ui) fn make_piece(work: &mut Work, rules: &mut RulesState) {
    if !can_make_piece(work) {
        work.notices.status = crate::i18n::tr("Select two or more shapes, or a group, to make a piece.").into();
        return;
    }
    rules.keep(work, |work| {
        work.checkpoint();
        work.doc.make_piece(&mut work.selection.shapes);
        let count = work.selection.shapes.len();
        work.notices.status = tf!("Made a piece of {count} shapes: each can be selected alone, and they move together.");
    });
}

pub(in crate::ui) fn can_make_piece(work: &Work) -> bool {
    work.selection.shapes.len() >= 2 || work.chosen_vectors().any(|v| v.is_group())
}

pub(in crate::ui) fn selection_in_piece(work: &Work) -> bool {
    work.chosen_vectors().any(|v| v.piece.is_some())
}

/// The shapes stay as they are, but no longer move together.
pub(in crate::ui) fn release_piece(work: &mut Work) {
    if !selection_in_piece(work) {
        return;
    }
    work.checkpoint();
    work.doc.vectors.release_pieces(&work.selection.shapes);
    work.selection.adjust_piece = false;
}

pub(in crate::ui) fn select_piece(work: &mut Work) {
    work.selection.shapes = work.doc.vectors.with_their_pieces(&work.selection.shapes);
}

/// Whether something selected can be taken apart.
pub(in crate::ui) fn can_ungroup(work: &Work) -> bool {
    work.chosen_vectors().any(|v| v.is_group() || v.paths.len() > 1)
}

/// Takes the selected groups apart by one level, each shape back on its own layer.
pub(in crate::ui) fn ungroup_selected(work: &mut Work, rules: &mut RulesState) {
    ungroup_with(work, rules, false, true);
}

/// `deep` takes apart the groups inside as well. Without `own_layers` everything stays on the
/// layer the group was on.
pub(in crate::ui) fn ungroup_with(work: &mut Work, rules: &mut RulesState, deep: bool, own_layers: bool) {
    rules.keep(work, |work| ungroup(work, deep, own_layers));
}

/// Puts these shapes in a new group, which ends up selected.
pub(in crate::ui::drawing) fn group_now(work: &mut Work, chosen: Vec<u64>) {
    work.selection.shapes = vec![work.doc.shape_groups_mut().make(&chosen)];
}

fn group_chosen(work: &mut Work) {
    let chosen: Vec<u64> = work.selection.shapes.iter().copied().filter(|id| work.doc.vectors.iter().any(|v| v.id() == *id)).collect();
    if chosen.len() < 2 {
        work.notices.status = crate::i18n::tr("Select two or more shapes to group.").into();
        return;
    }
    work.checkpoint();
    group_now(work, chosen);
}

fn ungroup(work: &mut Work, deep: bool, own_layers: bool) {
    let chosen: Vec<u64> = work.chosen_vectors().filter(|v| v.is_group() || v.paths.len() > 1).map(|v| v.id()).collect();
    if chosen.is_empty() {
        work.notices.status = crate::i18n::tr("Select a group to ungroup.").into();
        return;
    }
    work.checkpoint();
    work.doc.shape_groups_mut().take_apart(&mut work.selection.shapes, &chosen, deep, own_layers);
}
