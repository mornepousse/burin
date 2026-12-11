//! Choosing shapes and editing them: the selection, copy and paste, moving and aligning, groups and pieces, welding and subtracting, and adding a 3D component.

use crate::geom::{self, Path, P};
use crate::project::{Prim, Units, Vector};
use crate::ui::app::*;
use std::sync::Arc;

mod clipboard;
mod combine;
mod groups;
mod making;

/// The ids of the shapes chosen, to look shapes up in.
#[derive(Clone)]
pub(super) struct Chosen(Arc<std::collections::HashSet<u64>>);

impl Chosen {
    pub(super) fn has(&self, id: u64) -> bool {
        self.0.contains(&id)
    }
}

impl App {
    /// The shapes chosen, in the drawing's order.
    pub(crate) fn chosen_vectors(&self) -> impl Iterator<Item = &Vector> + Clone {
        let chosen = self.chosen();
        self.work.doc.vectors.iter().filter(move |v| chosen.has(v.id))
    }

    /// What is chosen, to look shapes up in: quick however many there are.
    pub(super) fn chosen(&self) -> Chosen {
        Chosen(Arc::new(self.work.selection.shapes.iter().copied().collect()))
    }

    pub(crate) fn selected_paths(&self) -> Vec<Path> {
        self.chosen_vectors().flat_map(|v| v.paths.iter().cloned()).collect()
    }

    pub(crate) fn selected_bbox(&self) -> Option<(P, P)> {
        geom::bbox(self.chosen_vectors().flat_map(|v| v.paths.iter()))
    }

    pub(crate) fn delete_selected(&mut self) {
        if self.work.selection.shapes.is_empty() {
            return;
        }
        self.work.checkpoint();
        let sel = std::mem::take(&mut self.work.selection.shapes);
        self.work.doc.vectors.retain(|v| !sel.contains(&v.id));
    }

    /// Turns, mirrors, stretches or moves the chosen shapes: each stays what it was drawn as.
    pub(crate) fn map_selected(&mut self, f: impl Fn(P) -> P) {
        self.work.doc.vectors.place(&self.work.selection.shapes, f);
    }

    /// What moves when the selection does: the rest of its pieces too, unless adjusting within one.
    pub(super) fn moving_ids(&self) -> Vec<u64> {
        if self.work.selection.adjust_piece {
            self.work.selection.shapes.clone()
        } else {
            self.work.doc.vectors.with_their_pieces(&self.work.selection.shapes)
        }
    }

    /// The box of what moves when the selection does.
    pub(super) fn moving_bbox(&self) -> Option<(P, P)> {
        let ids: std::collections::HashSet<u64> = self.moving_ids().into_iter().collect();
        geom::bbox(self.work.doc.vectors.iter().filter(|v| ids.contains(&v.id)).flat_map(|v| v.paths.iter()))
    }

    /// Reshapes what moves when the selection does: for what turns or flips a piece as one.
    pub(super) fn map_moving(&mut self, f: impl Fn(P) -> P) {
        let moving = self.moving_ids();
        let keep = std::mem::replace(&mut self.work.selection.shapes, moving);
        self.map_selected(f);
        self.work.selection.shapes = keep;
    }

    pub(crate) fn translate_selected(&mut self, dx: f64, dy: f64) {
        let ids = self.moving_ids();
        self.work.doc.vectors.translate(&ids, dx, dy);
        // Its rotation centre goes along with it.
        let key = self.centre_key();
        if let Some(c) = self.work.selection.rotate_centres.get_mut(&key) {
            *c = [c[0] + dx, c[1] + dy];
        }
    }

    /// What the selection's rotation centre is kept under: its shapes, in order of their ids.
    pub(super) fn centre_key(&self) -> Vec<u64> {
        let mut ids = self.work.selection.shapes.clone();
        ids.sort_unstable();
        ids
    }

    /// Moves the selection's rotation centre (or, with None, puts it back in the middle).
    pub(crate) fn set_rotation_centre(&mut self, at: Option<P>) {
        let key = self.centre_key();
        match at {
            Some(p) => {
                self.work.selection.rotate_centres.insert(key, p);
            }
            None => {
                self.work.selection.rotate_centres.remove(&key);
            }
        }
    }

    /// `ax`/`ay`: -1 left/bottom, 0 centre, 1 right/top of the job; `None` leaves that axis alone.
    pub(crate) fn align_selected(&mut self, ax: Option<i32>, ay: Option<i32>) {
        let Some((lo, hi)) = self.moving_bbox() else { return };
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
        self.translate_selected(dx, dy);
    }

    /// Draws the outline `distance` outside the selected closed shapes (or inside them), its
    /// corners `sharp` or rounded.
    pub(crate) fn offset_selected(&mut self, distance: f64, outward: bool, sharp: bool) {
        let loops: Vec<Vec<P>> = self.selected_paths().into_iter().filter(|p| p.closed && p.pts.len() >= 3).map(|p| p.pts).collect();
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
