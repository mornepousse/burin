//! Editing the chosen shapes (choosing them is `Work`'s): copy and paste, moving and aligning, groups and pieces, welding and subtracting, and adding a 3D component.

use crate::geom::{self, Path, P};
use crate::project::{Prim, Units};
use crate::ui::app::*;

pub(in crate::ui) mod combine;
pub(in crate::ui) mod groups;
mod making;

/// `ax`/`ay`: -1 left/bottom, 0 centre, 1 right/top of the job; `None` leaves that axis alone.
pub(in crate::ui) fn align_selected(work: &mut Work, ax: Option<i32>, ay: Option<i32>) {
    let Some((lo, hi)) = work.moving_bbox() else { return };
    work.checkpoint();
    let (w, h) = (work.doc.job.width(), work.doc.job.height());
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

/// Which side of the shapes an offset draws its outline on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) enum OffsetSides {
    Outward,
    Inward,
    Both,
}

impl OffsetSides {
    pub(in crate::ui) fn from_form(f: &crate::ui::app::XformForm) -> OffsetSides {
        match (f.offset_both, f.outward) {
            (true, _) => OffsetSides::Both,
            (false, true) => OffsetSides::Outward,
            (false, false) => OffsetSides::Inward,
        }
    }

    /// The signed distances to draw at: out is more, in is less.
    fn distances(self, distance: f64) -> Vec<f64> {
        let d = distance.abs();
        match self {
            OffsetSides::Outward => vec![d],
            OffsetSides::Inward => vec![-d],
            OffsetSides::Both => vec![d, -d],
        }
    }
}

/// Draws the outline `distance` outside the selected closed shapes, inside them or both (one
/// shape each side), its corners `sharp` or rounded; the shapes offset removed when `drop`.
pub(in crate::ui) fn offset_selected(work: &mut Work, distance: f64, sides: OffsetSides, sharp: bool, drop: bool) {
    let loops: Vec<Vec<P>> = work.selected_paths().into_iter().filter(|p| p.closed && p.pts.len() >= 3).map(|p| p.pts).collect();
    if loops.is_empty() {
        work.notices.status = crate::i18n::tr("Offset needs a closed shape.").into();
        return;
    }
    // Rounds drawn to a two hundredth of a millimetre.
    let sag = geom::arc_sag(work.doc.job.units == Units::Mm);
    let outlines: Vec<Vec<Vec<P>>> = sides
        .distances(distance)
        .into_iter()
        .map(|by| crate::geom::regions::grown(&loops, by, sharp, sag))
        .filter(|l| !l.is_empty())
        .collect();
    if outlines.is_empty() {
        work.notices.status = crate::i18n::tr("That offset leaves nothing: try a smaller distance.").into();
        return;
    }
    work.checkpoint();
    let piece = work.doc.vectors.shared_piece(&work.selection.shapes);
    let ids: Vec<u64> = outlines.into_iter().map(|l| work.doc.add_vector(l.into_iter().map(Path::closed).collect(), Prim::Free)).collect();
    if drop {
        let gone = std::mem::take(&mut work.selection.shapes);
        work.doc.vectors.retain(|v| !gone.contains(&v.id()));
    } else {
        work.doc.vectors.put_in_piece(&ids, piece);
    }
    work.selection.shapes = ids;
}

pub(in crate::ui) fn close_selected(work: &mut Work) {
    if work.selection.shapes.is_empty() {
        return;
    }
    work.checkpoint();
    work.doc.vectors.close(&work.selection.shapes);
}
