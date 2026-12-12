//! Convert Text to Curves: a text becomes plain shapes, one per letter.

use crate::ui::app::*;
use crate::ui::drawing::selection_edit::groups::group_now;

/// Convert Text to Curves: each selected text becomes plain shapes that can be edited point by
/// point, one per letter (its outline with its holes), the letters of one text grouped.
pub(in crate::ui) fn text_to_curves(work: &mut Work) {
    let texts: Vec<u64> = work.chosen_vectors().filter(|v| v.prim().is_text()).map(|v| v.id()).collect();
    if texts.is_empty() {
        work.notices.status = crate::i18n::tr("Select a text to convert.").into();
        return;
    }
    work.checkpoint();
    let mut now_selected: Vec<u64> = work.selection.shapes.iter().copied().filter(|id| !texts.contains(id)).collect();
    for id in texts {
        let Some(ids) = work.doc.letters_apart(id) else { continue };
        if ids.len() > 1 {
            group_now(work, &ids);
            now_selected.extend(work.selection.shapes.iter().copied());
        } else {
            now_selected.extend(ids);
        }
    }
    work.selection.shapes = now_selected;
    work.notices.status = crate::i18n::tr("Text converted to curves: its points can be edited now.").into();
}
