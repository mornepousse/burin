//! Trimming: the stretch of a line between its crossings with other lines is taken away.

use crate::geom::{self, lerp, segment_cross, Path, P};
use crate::ui::app::*;

/// The line a trim works on and where it is crossed.
struct TrimTarget {
    vi: usize,
    pi: usize,
    closed: bool,
    segs: Vec<(P, P)>,
    crossings: Vec<(f64, crate::ui::drawing::types::Elem)>,
    cuts: Vec<f64>,
    click: f64,
}

impl TrimTarget {
    fn point_at(&self, pos: f64) -> P {
        let i = (pos.floor().max(0.0) as usize).min(self.segs.len() - 1);
        lerp(self.segs[i].0, self.segs[i].1, pos - i as f64)
    }

    /// The line's points from one place along it to another.
    fn piece(&self, from: f64, to: f64) -> Vec<P> {
        let mut pts = vec![self.point_at(from)];
        let mut k = from.floor() + 1.0;
        while k < to {
            pts.push(self.point_at(k));
            k += 1.0;
        }
        pts.push(self.point_at(to));
        pts
    }

    /// What is left of the line once the stretch around the click is gone, and where along the
    /// line the new ends are.
    fn kept_pieces(&self) -> (Vec<Vec<P>>, Vec<f64>) {
        let (cuts, click) = (&self.cuts, self.click);
        let total = self.segs.len() as f64;
        let mut kept: Vec<Vec<P>> = Vec::new();
        let mut ends_made: Vec<f64> = Vec::new();
        if self.closed {
            // Keep everything except the stretch around the click.
            let before = cuts.iter().rev().find(|c| **c <= click).copied().unwrap_or(cuts.last().copied().unwrap_or(0.0) - total);
            let after = cuts.iter().find(|c| **c > click).copied().unwrap_or(cuts[0] + total);
            let (from, to) = (after, before + total);
            ends_made.push(before.rem_euclid(total));
            ends_made.push(after.rem_euclid(total));
            if to - from > geom::SAME {
                let mut pts = vec![self.point_at(from.rem_euclid(total))];
                let mut k = from.floor() + 1.0;
                while k < to {
                    pts.push(self.point_at(k.rem_euclid(total)));
                    k += 1.0;
                }
                pts.push(self.point_at(to.rem_euclid(total)));
                kept.push(pts);
            }
        } else {
            let before = cuts.iter().rev().find(|c| **c <= click).copied();
            let after = cuts.iter().find(|c| **c > click).copied();
            if let Some(b) = before {
                kept.push(self.piece(0.0, b));
                ends_made.push(b);
            }
            if let Some(a) = after {
                kept.push(self.piece(a, total));
                ends_made.push(a);
            }
        }
        (kept, ends_made)
    }

    /// The new ends that another shape made, each with what cut it there: a rule can tie them.
    fn ends_to_attach(&self, ends_made: &[f64], trimmed_id: u64) -> Vec<(u64, P, crate::ui::drawing::types::Elem)> {
        let total = self.segs.len() as f64;
        ends_made
            .iter()
            .filter_map(|pos| {
                let hit = self
                    .crossings
                    .iter()
                    .find(|c| (c.0 - pos).abs() < geom::SAME)
                    .or_else(|| self.crossings.iter().find(|c| (c.0.rem_euclid(total) - pos).abs() < geom::SAME))?;
                (hit.1.vector_id() != trimmed_id).then(|| (trimmed_id, self.point_at(*pos), hit.1))
            })
            .collect()
    }
}

impl App {
    /// Removes the stretch of line under `at` between its crossings with other lines.
    pub(crate) fn trim_at(&mut self, at: P, reach: f64, delete_whole: bool) -> bool {
        let done = self.keep_rules(|a| a.trim_inner(at, reach, delete_whole));
        self.attach_trim_ends();
        done
    }

    /// The line nearest `at` (within `reach`) and where the other lines cross it: what a trim there
    /// works from. `None` when no line is that near.
    fn trim_target(&self, at: P, reach: f64) -> Option<TrimTarget> {
        let (vi, pi, si) = self.nearest_segment(at, reach)?;
        let path = self.doc.vectors[vi].paths[pi].clone();
        let others = self.lines_around(vi, pi);
        let segs: Vec<(P, P)> = path.segments().collect();
        // Position along the line of every crossing, as segment index plus fraction.
        let mut crossings: Vec<(f64, crate::ui::drawing::types::Elem)> = Vec::new();
        for (i, (a, b)) in segs.iter().enumerate() {
            for (c, d, e) in &others {
                if let Some(t) = segment_cross(*a, *b, *c, *d) {
                    crossings.push((i as f64 + t, *e));
                }
            }
        }
        crossings.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut cuts: Vec<f64> = crossings.iter().map(|c| c.0).collect();
        cuts.dedup_by(|x, y| (*x - *y).abs() < geom::SAME);
        let (sa, sb) = segs[si];
        let along_seg = {
            let (dx, dy) = (sb[0] - sa[0], sb[1] - sa[1]);
            ((at[0] - sa[0]) * dx + (at[1] - sa[1]) * dy) / (dx * dx + dy * dy).max(geom::NIL)
        };
        let click = si as f64 + along_seg.clamp(0.0, 1.0);
        Some(TrimTarget { vi, pi, closed: path.closed, segs, crossings, cuts, click })
    }

    /// The stretch of line nearest `at` within `reach`: its shape, its path and its number along the path.
    fn nearest_segment(&self, at: P, reach: f64) -> Option<(usize, usize, usize)> {
        let mut best: Option<(f64, usize, usize, usize)> = None;
        // Only what can be seen and picked: lines on hidden layers or other sheets neither get cut
        // nor cut others.
        for (vi, v) in self.doc.vectors.iter().enumerate() {
            if !self.doc.can_pick(v) {
                continue;
            }
            for (pi, path) in v.paths.iter().enumerate() {
                for (si, (a, b)) in path.segments().enumerate() {
                    let d = geom::dist2_seg(at, a, b);
                    if d <= reach * reach && best.is_none_or(|x| d < x.0) {
                        best = Some((d, vi, pi, si));
                    }
                }
            }
        }
        best.map(|(_, vi, pi, si)| (vi, pi, si))
    }

    /// Every other line, with what a rule would call it.
    fn lines_around(&self, vi: usize, pi: usize) -> Vec<(P, P, crate::ui::drawing::types::Elem)> {
        let mut others: Vec<(P, P, crate::ui::drawing::types::Elem)> = Vec::new();
        for (ovi, v) in self.doc.vectors.iter().enumerate() {
            if !self.doc.shows(v) {
                continue;
            }
            let whole = crate::ui::drawing::constraints::round_shape(v).is_some();
            for (opi, p) in v.paths.iter().enumerate() {
                if ovi == vi && opi == pi {
                    continue;
                }
                for (osi, (c, d)) in p.segments().enumerate() {
                    let e = if whole {
                        crate::ui::drawing::types::Elem::Round { v: v.id }
                    } else {
                        crate::ui::drawing::types::Elem::Seg { v: v.id, path: opi, seg: osi }
                    };
                    others.push((c, d, e));
                }
            }
        }
        others
    }

    /// What a trim at `at` would take away, to show before the click: the stretch of line between
    /// the crossings either side (the whole line when nothing crosses it), and the point on the line.
    pub(crate) fn trim_preview(&self, at: P, reach: f64) -> Option<(Vec<P>, P, bool)> {
        let t = self.trim_target(at, reach)?;
        let total = t.segs.len() as f64;
        let on = t.point_at(t.click);
        if t.cuts.is_empty() {
            let mut whole: Vec<P> = t.segs.iter().map(|s| s.0).collect();
            if let Some(last) = t.segs.last() {
                whole.push(last.1);
            }
            return Some((whole, on, false));
        }
        let (from, to) = if t.closed {
            // With no cuts it returned just above.
            let before = t.cuts.iter().rev().find(|c| **c <= t.click).copied().unwrap_or(*t.cuts.last().unwrap() - total);
            let after = t.cuts.iter().find(|c| **c > t.click).copied().unwrap_or(t.cuts[0] + total);
            (before, after)
        } else {
            (
                t.cuts.iter().rev().find(|c| **c <= t.click).copied().unwrap_or(0.0),
                t.cuts.iter().find(|c| **c > t.click).copied().unwrap_or(total),
            )
        };
        let mut pts = vec![t.point_at(from.rem_euclid(total))];
        let mut k = from.floor() + 1.0;
        while k < to {
            pts.push(t.point_at(k.rem_euclid(total)));
            k += 1.0;
        }
        pts.push(t.point_at(if t.closed { to.rem_euclid(total) } else { to }));
        Some((pts, on, true))
    }

    fn trim_inner(&mut self, at: P, reach: f64, delete_whole: bool) -> bool {
        let Some(t) = self.trim_target(at, reach) else { return false };
        let (vi, pi) = (t.vi, t.pi);
        if delete_whole {
            self.checkpoint();
            self.doc.vectors[vi].paths.remove(pi);
            if self.doc.vectors[vi].paths.is_empty() {
                let id = self.doc.vectors.remove(vi).id;
                self.selected.retain(|s| *s != id);
            }
            return true;
        }
        if t.cuts.is_empty() {
            self.status = crate::i18n::tr("That line doesn't cross anything. Hold Shift and click to delete it.").into();
            return false;
        }
        let (kept, ends_made) = t.kept_pieces();
        let trimmed_id = self.doc.vectors[vi].id;
        self.trim_ends = t.ends_to_attach(&ends_made, trimmed_id);
        self.checkpoint();
        let v = &mut self.doc.vectors[vi];
        v.prim = Prim::Free;
        v.paths.remove(pi);
        for pts in kept {
            v.paths.push(Path::open(pts));
        }
        if v.paths.is_empty() {
            let id = self.doc.vectors.remove(vi).id;
            self.selected.retain(|s| *s != id);
        }
        true
    }
}
