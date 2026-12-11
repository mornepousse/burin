//! Trimming: the stretch of a line between its crossings with other lines is taken away.

use crate::geom::P;
use crate::project::constraints::TrimEnd;
use crate::project::shapes::TrimTarget;
use crate::ui::app::*;
use crate::ui::drawing::constraints::RulesState;

/// Removes the stretch of line under `at` between its crossings with other lines.
pub(in crate::ui) fn trim_at(work: &mut Work, rules: &mut RulesState, at: P, reach: f64, delete_whole: bool) -> bool {
    let trimmed = rules.keep(work, |work| trim(work, at, reach, delete_whole));
    let done = trimmed.is_some();
    rules.attach_trim_ends(work, trimmed.unwrap_or_default());
    done
}

/// Trims the line under `at`: the ends that made, or none when nothing was trimmed.
fn trim(work: &mut Work, at: P, reach: f64, delete_whole: bool) -> Option<Vec<TrimEnd>> {
    let Some(t) = TrimTarget::at(&work.doc.vectors, work.doc.sight(), at, reach) else { return None };
    if !delete_whole && !t.is_crossed() {
        work.notices.status = crate::i18n::tr("That line doesn't cross anything. Hold Shift and click to delete it.").into();
        return None;
    }
    work.checkpoint();
    let ends = if delete_whole {
        t.delete(&mut work.doc.vectors);
        Vec::new()
    } else {
        t.trim(&mut work.doc.vectors)
    };
    work.selection.shapes.retain(|s| work.doc.vectors.iter().any(|v| v.id == *s));
    Some(ends)
}
