//! Choosing shapes and editing them: the selection, copy and paste, moving and aligning, groups and pieces, welding and subtracting, and adding a 3D component.

use crate::geom::{self, Path, P};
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
        self.doc.vectors.iter().filter(move |v| chosen.has(v.id))
    }

    /// What is chosen, to look shapes up in: quick however many there are.
    pub(super) fn chosen(&self) -> Chosen {
        Chosen(Arc::new(self.selected.iter().copied().collect()))
    }

    pub(crate) fn selected_paths(&self) -> Vec<Path> {
        self.chosen_vectors().flat_map(|v| v.paths.iter().cloned()).collect()
    }

    pub(crate) fn selected_bbox(&self) -> Option<(P, P)> {
        geom::bbox(self.chosen_vectors().flat_map(|v| v.paths.iter()))
    }

    pub(crate) fn delete_selected(&mut self) {
        if self.selected.is_empty() {
            return;
        }
        self.checkpoint();
        let sel = std::mem::take(&mut self.selected);
        self.doc.vectors.retain(|v| !sel.contains(&v.id));
    }

    pub(crate) fn map_selected(&mut self, f: impl Fn(P) -> P) {
        for v in self.doc.vectors.iter_mut().filter(|v| self.selected.contains(&v.id)) {
            v.carry_turn(&f);
            // A curve keeps its anchors and handles, moved the same way.
            if matches!(v.prim, Prim::Bezier { .. }) {
                v.prim = v.prim.mapped(&f);
                v.paths = v.prim.paths();
                continue;
            }
            for p in v.paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
                *p = f(*p);
            }
            v.prim = Prim::Free;
        }
    }

    /// What moves when the selection does: the rest of its pieces too, unless adjusting within one.
    pub(super) fn moving_ids(&self) -> Vec<u64> {
        if self.adjust_piece {
            self.selected.clone()
        } else {
            self.doc.with_their_pieces(&self.selected)
        }
    }

    /// The box of what moves when the selection does.
    pub(super) fn moving_bbox(&self) -> Option<(P, P)> {
        let ids: std::collections::HashSet<u64> = self.moving_ids().into_iter().collect();
        geom::bbox(self.doc.vectors.iter().filter(|v| ids.contains(&v.id)).flat_map(|v| v.paths.iter()))
    }

    /// Reshapes what moves when the selection does: for what turns or flips a piece as one.
    pub(super) fn map_moving(&mut self, f: impl Fn(P) -> P) {
        let moving = self.moving_ids();
        let keep = std::mem::replace(&mut self.selected, moving);
        self.map_selected(f);
        self.selected = keep;
    }

    pub(crate) fn translate_selected(&mut self, dx: f64, dy: f64) {
        let ids = self.moving_ids();
        self.translate_ids(&ids, dx, dy);
        // Its rotation centre goes along with it.
        let key = self.centre_key();
        if let Some(c) = self.rotate_centres.get_mut(&key) {
            *c = [c[0] + dx, c[1] + dy];
        }
    }

    /// What the selection's rotation centre is kept under: its shapes, in order of their ids.
    pub(super) fn centre_key(&self) -> Vec<u64> {
        let mut ids = self.selected.clone();
        ids.sort_unstable();
        ids
    }

    /// Moves the selection's rotation centre (or, with None, puts it back in the middle).
    pub(crate) fn set_rotation_centre(&mut self, at: Option<P>) {
        let key = self.centre_key();
        match at {
            Some(p) => {
                self.rotate_centres.insert(key, p);
            }
            None => {
                self.rotate_centres.remove(&key);
            }
        }
    }

    pub(crate) fn translate_ids(&mut self, ids: &[u64], dx: f64, dy: f64) {
        for v in self.doc.vectors.iter_mut().filter(|v| ids.contains(&v.id)) {
            for p in v.paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
                p[0] += dx;
                p[1] += dy;
            }
            v.prim.translate(dx, dy);
        }
    }

    /// `ax`/`ay`: -1 left/bottom, 0 centre, 1 right/top of the job; `None` leaves that axis alone.
    pub(crate) fn align_selected(&mut self, ax: Option<i32>, ay: Option<i32>) {
        let Some((lo, hi)) = self.moving_bbox() else { return };
        self.checkpoint();
        let (w, h) = (self.doc.job.width, self.doc.job.height);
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
            self.status = crate::i18n::tr("Offset needs a closed shape.").into();
            return;
        }
        let by = if outward { distance.abs() } else { -distance.abs() };
        // Rounds drawn to a two hundredth of a millimetre.
        let sag = geom::arc_sag(self.doc.job.units == Units::Mm);
        let loops = crate::model3d::solid::grown(&loops, by, sharp, sag);
        if loops.is_empty() {
            self.status = crate::i18n::tr("That offset leaves nothing: try a smaller distance.").into();
            return;
        }
        self.checkpoint();
        let piece = self.doc.shared_piece(&self.selected);
        let id = self.doc.add_vector(loops.into_iter().map(Path::closed).collect(), Prim::Free);
        self.doc.put_in_piece(&[id], piece);
        self.selected = vec![id];
    }

    pub(super) fn close_selected(&mut self) {
        if self.selected.is_empty() {
            return;
        }
        self.checkpoint();
        for v in self.doc.vectors.iter_mut().filter(|v| self.selected.contains(&v.id)) {
            for p in &mut v.paths {
                if p.pts.len() >= 3 {
                    p.closed = true;
                }
            }
            v.prim = Prim::Free;
        }
    }

    pub(crate) fn refresh_model(&mut self) {
        if !self.model_dirty {
            return;
        }
        self.model_dirty = false;
        self.doc.put_on_levels();
        // Coarser while one of its handles is dragged, to keep up with it.
        let points = self.doc.job.points();
        self.model =
            self.doc.model_heights(if self.shape_handles.held.is_some() || self.replace_below.as_ref().is_some_and(|r| r.is_held()) {
                points.min(80_000)
            } else {
                points
            });
        self.bump_surface();
    }
}
