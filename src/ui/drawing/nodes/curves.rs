//! Turning the picked shapes' lines into curves, and closing or opening them.

use crate::i18n::tr;
use crate::project::Prim;
use crate::ui::app::*;

/// The selected shapes that can become curves with points: one line each, not curves already,
/// and with no drawing rule on them.
pub(super) fn convertible_to_curves(work: &Work) -> Vec<u64> {
    work.doc.can_become_curves(&work.selection.shapes)
}

/// Makes the selected shapes curves with points, to edit with this tool: corners where they
/// turn sharply, smooth points where they bend.
pub(super) fn convert_to_curves(work: &mut Work) {
    let ids = convertible_to_curves(work);
    if ids.is_empty() {
        work.notices.status = tr("Select shapes made of one line, with no drawing rule on them.").into();
        return;
    }
    work.checkpoint();
    work.doc.make_curves(&ids);
    work.notices.status = tn!(ids.len(), "{} shape made a curve with points.", "{} shapes made curves with points.", ids.len());
}

/// Closes the selected open curves (their ends joined by a straight piece), or opens a closed
/// one between its last point and its first.
pub(super) fn toggle_closed_curves(work: &mut Work) {
    let ids: Vec<u64> =
        work.chosen_vectors().filter(|v| matches!(v.prim(), Prim::Bezier { anchors, .. } if anchors.len() >= 2)).map(|v| v.id()).collect();
    if ids.is_empty() {
        return;
    }
    work.checkpoint();
    let closed_now = work.doc.vectors.toggle_closed(&ids);
    work.selection.picked_nodes.clear();
    work.notices.status = if closed_now > 0 { tr("Line closed.").into() } else { tr("Line opened.").into() };
}
