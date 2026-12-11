//! Editing the chosen shapes (choosing them is `Work`'s): copy and paste, moving and aligning, groups and pieces, welding and subtracting, and adding a 3D component.

use crate::geom::{self, Path, P};
use crate::project::{Prim, Units};
use crate::ui::app::*;

mod clipboard;
pub(in crate::ui) mod combine;
pub(in crate::ui) mod groups;
mod making;

/// `ax`/`ay`: -1 left/bottom, 0 centre, 1 right/top of the job; `None` leaves that axis alone.
pub(in crate::ui) fn align_selected(work: &mut Work, ax: Option<i32>, ay: Option<i32>) {
    let Some((lo, hi)) = work.moving_bbox() else { return };
    work.checkpoint();
    let (w, h) = (work.doc.job.width, work.doc.job.height);
    let dx = match ax {
        Some(-1) => -lo[0],
        Some(1) => w - hi[0],
        Some(_) => w / 2.0 - (lo[0] + hi[0]) / 2.0,
        None => 0.0,
    };
    let dy = match ay {
        Some(-1) => -lo[1],
        Some(1) => h - hi[1],
        Some(_) => h / 2.0 - (lo[1] + hi[1]) / 2.0,
        None => 0.0,
    };
    work.translate_selected(dx, dy);
}

/// Draws the outline `distance` outside the selected closed shapes (or inside them), its
/// corners `sharp` or rounded.
pub(in crate::ui) fn offset_selected(work: &mut Work, distance: f64, outward: bool, sharp: bool) {
    let loops: Vec<Vec<P>> = work.selected_paths().into_iter().filter(|p| p.closed && p.pts.len() >= 3).map(|p| p.pts).collect();
    if loops.is_empty() {
        work.notices.status = crate::i18n::tr("Offset needs a closed shape.").into();
        return;
    }
    let by = if outward { distance.abs() } else { -distance.abs() };
    // Rounds drawn to a two hundredth of a millimetre.
    let sag = geom::arc_sag(work.doc.job.units == Units::Mm);
    let loops = crate::geom::regions::grown(&loops, by, sharp, sag);
    if loops.is_empty() {
        work.notices.status = crate::i18n::tr("That offset leaves nothing: try a smaller distance.").into();
        return;
    }
    work.checkpoint();
    let piece = work.doc.vectors.shared_piece(&work.selection.shapes);
    let id = work.doc.add_vector(loops.into_iter().map(Path::closed).collect(), Prim::Free);
    work.doc.vectors.put_in_piece(&[id], piece);
    work.selection.shapes = vec![id];
}

pub(in crate::ui) fn close_selected(work: &mut Work) {
    if work.selection.shapes.is_empty() {
        return;
    }
    work.checkpoint();
    work.doc.vectors.close(&work.selection.shapes);
}
