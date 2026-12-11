//! Which shape is under the pointer, and which a selection box takes.

use crate::geom::{self, P};
use crate::ui::app::App;
use egui::Pos2;

impl App {
    pub(in crate::ui::drawing) fn visible_vectors(&self) -> impl Iterator<Item = &crate::project::Vector> {
        self.work.doc.vectors.iter().filter(|v| self.work.doc.sight().shows(v))
    }

    fn pickable(&self, v: &crate::project::Vector) -> bool {
        self.work.doc.sight().can_pick(v)
    }

    /// The shape whose outline is under the pointer.
    pub(crate) fn pick_edge(&self, at: Pos2) -> Option<u64> {
        let w = self.drawing.view2d.to_world(at);
        let reach = (6.0 / self.drawing.view2d.scale) as f64;
        let mut best: Option<(f64, u64)> = None;
        for v in self.visible_vectors().filter(|v| self.pickable(v)) {
            for (a, b) in v.paths.iter().flat_map(|p| p.segments()) {
                let d = geom::dist2_seg(w, a, b);
                if d <= reach * reach && best.is_none_or(|(old, id)| self.picks_over(d, v.id, old, id)) {
                    best = Some((d, v.id));
                }
            }
        }
        best.map(|(_, id)| id)
    }

    /// Whether a shape `near` away beats the one found so far. Shapes lying on each other (a copy
    /// pasted in place) are equally near: then the selected one wins, else the one drawn last (on top).
    fn picks_over(&self, near: f64, id: u64, old_near: f64, old_id: u64) -> bool {
        let tie = (near - old_near).abs() <= geom::NIL + 1e-9 * old_near.abs();
        if !tie {
            return near < old_near;
        }
        let (new_sel, old_sel) = (self.work.selection.shapes.contains(&id), self.work.selection.shapes.contains(&old_id));
        new_sel || !old_sel
    }

    /// The shape under the pointer: nearest edge first, then the smallest shape around it.
    pub(crate) fn pick(&self, at: Pos2) -> Option<u64> {
        if let Some(id) = self.pick_edge(at) {
            return Some(id);
        }
        let w = self.drawing.view2d.to_world(at);
        let mut inside: Option<(f64, u64)> = None;
        for v in self.visible_vectors().filter(|v| self.pickable(v)) {
            if geom::inside_even_odd(&v.paths, w) {
                let (lo, hi) = geom::bbox(&v.paths)?;
                let area = (hi[0] - lo[0]) * (hi[1] - lo[1]);
                if inside.is_none_or(|(old, old_id)| self.picks_over(area, v.id, old, old_id)) {
                    inside = Some((area, v.id));
                }
            }
        }
        inside.map(|(_, id)| id)
    }

    /// The shapes a selection box takes: those wholly inside it, and those it `touches` as well.
    /// A box lying entirely within a large shape doesn't touch its outline, so doesn't take it.
    pub(super) fn box_picks(&self, a: P, b: P, touches: bool) -> Vec<u64> {
        let lo = [a[0].min(b[0]), a[1].min(b[1])];
        let hi = [a[0].max(b[0]), a[1].max(b[1])];
        self.visible_vectors()
            .filter(|v| self.pickable(v))
            .filter(|v| {
                let Some((low, high)) = geom::bbox(&v.paths) else { return false };
                if low[0] >= lo[0] && low[1] >= lo[1] && high[0] <= hi[0] && high[1] <= hi[1] {
                    return true;
                }
                touches && v.paths.iter().any(|p| p.segments().any(|(s, e)| geom::segment_meets_box(s, e, lo, hi)))
            })
            .map(|v| v.id)
            .collect()
    }
}

/// A selection box drawn from right to left also takes what it touches.
pub(super) fn box_touches(start: Pos2, now: Pos2) -> bool {
    now.x < start.x
}
