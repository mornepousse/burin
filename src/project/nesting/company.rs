//! What goes along with a part when it is nested: the 3D shapes over it and the shapes on the other face.

use super::Nesting;
use crate::geometry::geom::{self, P};
use crate::project::shapes::Block;
use crate::project::{Doc, Vector};

/// What goes along with a part: the 3D shapes over it, and the shapes on the job's other face.
#[derive(Clone, Debug, Default)]
pub(super) struct Company {
    /// By a part's first shape.
    by_part: std::collections::HashMap<u64, (Vec<usize>, Vec<u64>)>,
}

impl Company {
    pub(super) fn of(&self, ids: &[u64]) -> (Vec<usize>, Vec<u64>) {
        ids.iter().find_map(|id| self.by_part.get(id)).cloned().unwrap_or_default()
    }
}

impl Company {
    /// What goes along with each part: the 3D shapes wholly over it, and the shapes wholly over it
    /// on the other face of a two-sided job.
    pub(super) fn of_parts(doc: &Doc, parts: &[Block]) -> Company {
        let mut out = Company::default();
        // The smallest part that holds a box: a part may lie in another's hole.
        let holder = |lo: P, hi: P| {
            let e = 1e-6 * (hi[0] - lo[0] + hi[1] - lo[1]);
            parts
                .iter()
                .filter(|b| lo[0] >= b.lo[0] - e && lo[1] >= b.lo[1] - e && hi[0] <= b.hi[0] + e && hi[1] <= b.hi[1] + e)
                .min_by(|a, b| {
                    let area = |x: &Block| (x.hi[0] - x.lo[0]) * (x.hi[1] - x.lo[1]);
                    area(a).total_cmp(&area(b))
                })
                .and_then(|b| b.ids.first().copied())
        };
        for (i, c) in doc.components.iter().enumerate().filter(|(_, c)| !c.whole) {
            if let Some(id) = geom::bbox(&c.paths).and_then(|(lo, hi)| holder(lo, hi)) {
                out.by_part.entry(id).or_default().0.push(i);
            }
        }
        if doc.job.two_sided {
            let chosen: Vec<u64> = parts.iter().flat_map(|b| b.ids.iter().copied()).collect();
            let other = |v: &&Vector| v.sheet == doc.active_sheet && v.face != doc.active_face && !chosen.contains(&v.id);
            for v in doc.vectors.iter().filter(other) {
                let Some((lo, hi)) = geom::bbox(&v.paths) else { continue };
                let (a, b) = (doc.job.through(lo), doc.job.through(hi));
                let (lo, hi) = ([a[0].min(b[0]), a[1].min(b[1])], [a[0].max(b[0]), a[1].max(b[1])]);
                if let Some(id) = holder(lo, hi) {
                    out.by_part.entry(id).or_default().1.push(v.id);
                }
            }
        }
        out
    }
}

impl Nesting<'_> {
    /// Makes the extra copies the chosen parts ask for (their nesting copies), so they're laid
    /// out with the rest, and adds them to the selection. A piece is copied whole, as a new
    /// piece. The counts go back to one once the copies are made, so nesting again doesn't
    /// multiply them.
    pub(super) fn make_nest_copies(&mut self, boundary: Option<u64>) {
        let items: Vec<Vector> = self.chosen().into_iter().filter(|v| Some(v.id) != boundary).collect();
        for b in self.blocks(&items) {
            let copies = b.ids.iter().filter_map(|id| self.doc.nest_copies.get(id)).copied().max().unwrap_or(1);
            for id in &b.ids {
                self.doc.nest_copies.remove(id);
            }
            for _ in 1..copies {
                self.copy_part(&b.ids);
            }
        }
    }

    /// Copies a part where it is, with what goes along with it, and adds the copy to the selection:
    /// its shapes.
    pub(super) fn copy_part(&mut self, ids: &[u64]) -> Vec<u64> {
        let originals: Vec<Vector> = self.doc.vectors.iter().filter(|v| ids.contains(&v.id)).cloned().collect();
        let piece = originals.iter().find_map(|v| v.piece).map(|_| self.doc.new_id());
        let mut made = Vec::new();
        for mut v in originals {
            v.id = self.doc.new_id();
            if v.piece.is_some() {
                v.piece = piece;
            }
            made.push(v.id);
            self.doc.vectors.push(v);
        }
        self.selected.extend(&made);
        let (comps, others) = self.company.of(ids);
        if let Some(first) = made.first() {
            let mut along: (Vec<usize>, Vec<u64>) = Default::default();
            for c in comps {
                along.0.push(self.doc.components.len());
                self.doc.components.push(self.doc.components[c].clone());
            }
            for mut v in self.doc.vectors.iter().filter(|v| others.contains(&v.id)).cloned().collect::<Vec<_>>() {
                v.id = self.doc.new_id();
                along.1.push(v.id);
                self.doc.vectors.push(v);
            }
            self.company.by_part.insert(*first, along);
        }
        made
    }

    /// Moves a part, and what goes along with it.
    pub(super) fn shift_part(&mut self, ids: &[u64], dx: f64, dy: f64) {
        self.doc.vectors.translate(ids, dx, dy);
        let (comps, others) = self.company.of(ids);
        for c in comps {
            crate::model3d::clip3d::shift_component(&mut self.doc.components[c], [dx, dy]);
            self.model_changed = true;
        }
        let (ox, oy) = if self.doc.job.flip_around_y { (-dx, dy) } else { (dx, -dy) };
        self.doc.vectors.translate(&others, ox, oy);
    }

    /// Turns a part, and what goes along with it.
    pub(super) fn turn_part(&mut self, ids: &[u64], f: impl Fn(P) -> P) {
        self.doc.vectors.place(ids, &f);
        let (comps, others) = self.company.of(ids);
        for c in comps {
            for p in self.doc.components[c].paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
                *p = f(*p);
            }
            self.model_changed = true;
        }
        let job = &self.doc.job;
        self.doc.vectors.place(&others, |p| job.through(f(job.through(p))));
    }

    /// Whether a part may be turned: not with a 3D shape made from a picture or a model, whose
    /// heights only go straight along the sheet.
    pub(super) fn may_turn(&self, ids: &[u64]) -> bool {
        self.company.of(ids).0.iter().all(|c| self.doc.components[*c].surface.is_none())
    }
}
