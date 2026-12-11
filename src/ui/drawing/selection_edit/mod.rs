//! Editing the chosen shapes (choosing them is `Work`'s): copy and paste, moving and aligning, groups and pieces, welding and subtracting, and adding a 3D component.

use crate::geom::{self, Path, P};
use crate::project::{Prim, Units};
use crate::ui::app::*;

mod clipboard;
mod combine;
mod groups;
mod making;

impl App {
    /// `ax`/`ay`: -1 left/bottom, 0 centre, 1 right/top of the job; `None` leaves that axis alone.
    pub(crate) fn align_selected(&mut self, ax: Option<i32>, ay: Option<i32>) {
        let Some((lo, hi)) = self.work.moving_bbox() else { return };
        self.work.checkpoint();
        let (w, h) = (self.work.doc.job.width, self.work.doc.job.height);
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
        self.work.translate_selected(dx, dy);
    }

    /// Draws the outline `distance` outside the selected closed shapes (or inside them), its
    /// corners `sharp` or rounded.
    pub(crate) fn offset_selected(&mut self, distance: f64, outward: bool, sharp: bool) {
        let loops: Vec<Vec<P>> = self.work.selected_paths().into_iter().filter(|p| p.closed && p.pts.len() >= 3).map(|p| p.pts).collect();
        if loops.is_empty() {
            self.work.notices.status = crate::i18n::tr("Offset needs a closed shape.").into();
            return;
        }
        let by = if outward { distance.abs() } else { -distance.abs() };
        // Rounds drawn to a two hundredth of a millimetre.
        let sag = geom::arc_sag(self.work.doc.job.units == Units::Mm);
        let loops = crate::geom::regions::grown(&loops, by, sharp, sag);
        if loops.is_empty() {
            self.work.notices.status = crate::i18n::tr("That offset leaves nothing: try a smaller distance.").into();
            return;
        }
        self.work.checkpoint();
        let piece = self.work.doc.vectors.shared_piece(&self.work.selection.shapes);
        let id = self.work.doc.add_vector(loops.into_iter().map(Path::closed).collect(), Prim::Free);
        self.work.doc.vectors.put_in_piece(&[id], piece);
        self.work.selection.shapes = vec![id];
    }

    pub(crate) fn close_selected(&mut self) {
        if self.work.selection.shapes.is_empty() {
            return;
        }
        self.work.checkpoint();
        self.work.doc.vectors.close(&self.work.selection.shapes);
    }

    pub(crate) fn refresh_model(&mut self) {
        if !self.work.model_dirty {
            return;
        }
        self.work.model_dirty = false;
        self.work.doc.put_on_levels();
        // Coarser while one of its handles is dragged, to keep up with it.
        let points = self.work.doc.job.points();
        self.work.model = self.work.doc.model().heights(
            if self.model3d.shape_handles.held.is_some() || self.model3d.replace_below.as_ref().is_some_and(|r| r.is_held()) {
                points.min(80_000)
            } else {
                points
            },
        );
        self.bump_surface();
    }
}
