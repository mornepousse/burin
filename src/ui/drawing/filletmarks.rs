//! Fillets remembered: each corner rounded with Create Fillets keeps what it was, so a second click
//! on it puts the corner back, or rounds it again another way when another kind or radius is set,
//! even long after (it's saved with the job, and still found when the shape has been moved).

use crate::geom::P;
use crate::i18n::tr;
use crate::ui::app::*;
use crate::ui::drawing::edit::FilletKind;
use serde::{Deserialize, Serialize};

/// Points this close, in job units, count as the same.
const SAME_POINT: f64 = 1e-6;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct FilletMark {
    pub vector: u64,
    pub path: usize,
    /// The points the fillet replaced (the corner), and the ones it put there.
    pub was: Vec<P>,
    pub now: Vec<P>,
    pub kind: FilletKind,
    pub radius: f64,
}

impl FilletMark {
    /// The mark for a line that went from `old` to `new` points: the stretch that changed.
    pub(super) fn between(vector: u64, path: usize, old: &[P], new: &[P], kind: FilletKind, radius: f64) -> Option<Self> {
        let same = |a: P, b: P| (a[0] - b[0]).abs() < SAME_POINT && (a[1] - b[1]).abs() < SAME_POINT;
        let before = old.iter().zip(new).take_while(|(a, b)| same(**a, **b)).count();
        let most = old.len().min(new.len()) - before;
        let after = old.iter().rev().zip(new.iter().rev()).take(most).take_while(|(a, b)| same(**a, **b)).count();
        let (was, now) = (old[before..old.len() - after].to_vec(), new[before..new.len() - after].to_vec());
        (!now.is_empty()).then_some(FilletMark { vector, path, was, now, kind, radius })
    }
}

impl App {
    /// Where mark `m`'s rounded corner is now: the shape, the first of its points along the line,
    /// and how far the shape has been moved since.
    fn locate_fillet(&self, m: &FilletMark) -> Option<(usize, usize, P)> {
        let vi = self.doc.vectors.iter().position(|v| v.id == m.vector)?;
        let path = self.doc.vectors[vi].paths.get(m.path)?;
        let (pts, n) = (&path.pts, path.pts.len());
        if m.now.len() > n {
            return None;
        }
        'start: for k in 0..n {
            let d = [pts[k][0] - m.now[0][0], pts[k][1] - m.now[0][1]];
            for (j, q) in m.now.iter().enumerate().skip(1) {
                let at = k + j;
                if at >= n && !path.closed {
                    continue 'start;
                }
                let p = pts[at % n];
                if (p[0] - q[0] - d[0]).abs() > SAME_POINT || (p[1] - q[1] - d[1]).abs() > SAME_POINT {
                    continue 'start;
                }
            }
            return Some((vi, k, d));
        }
        None
    }

    /// The rounded corner under `at` (within `reach`), by its place in the list of marks.
    pub(super) fn fillet_mark_at(&self, at: P, reach: f64) -> Option<usize> {
        let mut best: Option<(f64, usize)> = None;
        for (i, m) in self.doc.fillets.iter().enumerate() {
            let Some((vi, _, d)) = self.locate_fillet(m) else { continue };
            if !self.doc.can_pick(&self.doc.vectors[vi]) {
                continue;
            }
            let moved: Vec<P> = m.now.iter().chain(m.was.iter()).map(|p| [p[0] + d[0], p[1] + d[1]]).collect();
            let near = moved.iter().map(|p| (p[0] - at[0]).hypot(p[1] - at[1])).fold(f64::MAX, f64::min);
            let along = m
                .now
                .windows(2)
                .map(|w| crate::geom::dist2_seg(at, [w[0][0] + d[0], w[0][1] + d[1]], [w[1][0] + d[0], w[1][1] + d[1]]).sqrt())
                .fold(f64::MAX, f64::min);
            let gap = near.min(along);
            if gap <= reach && best.is_none_or(|b| gap < b.0) {
                best = Some((gap, i));
            }
        }
        best.map(|(_, i)| i)
    }

    /// What putting mark `m`'s corner back would draw: the line through it as it was.
    pub(super) fn fillet_mark_preview(&self, m: usize, at: P) -> Option<(P, Option<Vec<P>>)> {
        let mark = self.doc.fillets.get(m)?;
        let (vi, k, d) = self.locate_fillet(mark)?;
        let path = &self.doc.vectors[vi].paths[mark.path];
        let n = path.pts.len();
        let before = path.pts[(k + n - 1) % n];
        let after = path.pts[(k + mark.now.len()) % n];
        let was: Vec<P> = mark.was.iter().map(|p| [p[0] + d[0], p[1] + d[1]]).collect();
        let corner =
            was.iter().copied().min_by(|a, b| (a[0] - at[0]).hypot(a[1] - at[1]).total_cmp(&(b[0] - at[0]).hypot(b[1] - at[1])))?;
        let mut line = vec![before];
        line.extend(was);
        line.push(after);
        Some((corner, Some(line)))
    }

    /// Puts back the corner of mark `m` as it was. Its corner point, or None when it can't be found.
    fn unfillet_inner(&mut self, m: usize) -> Option<P> {
        let mark = self.doc.fillets.get(m)?.clone();
        let (vi, k, d) = self.locate_fillet(&mark)?;
        self.checkpoint();
        let was: Vec<P> = mark.was.iter().map(|p| [p[0] + d[0], p[1] + d[1]]).collect();
        let v = &mut self.doc.vectors[vi];
        let path = &mut v.paths[mark.path];
        // Taken from the start of the line, so a rounded corner across its first point comes back too.
        // Then turned back, so the line starts where it did.
        path.pts.rotate_left(k);
        path.pts.splice(0..mark.now.len(), was.iter().copied());
        path.pts.rotate_right(k);
        v.prim = Prim::Free;
        self.doc.fillets.remove(m);
        was.first().copied()
    }

    /// A click on a corner rounded before: with the same kind and radius set, the corner comes back
    /// as it was; with another, it's rounded again that way. False when no rounded corner is there.
    pub(crate) fn refillet_at(&mut self, at: P, reach: f64, radius: f64, kind: FilletKind) -> bool {
        let Some(m) = self.fillet_mark_at(at, reach) else { return false };
        let mark = self.doc.fillets[m].clone();
        let same = mark.kind == kind && (mark.radius - radius).abs() < crate::geom::SAME;
        // The point of the corner it was, nearest the click, to round again.
        let corner = self.fillet_mark_preview(m, at).map(|p| p.0);
        let back = self.keep_rules(|a| a.unfillet_inner(m));
        if back.is_none() {
            return false;
        }
        if same {
            self.status = tr("Corner put back as it was.").into();
        } else if let Some(c) = corner {
            if self.fillet_at(c, reach, radius, kind) {
                self.status = tr("Fillet changed.").into();
            }
        }
        true
    }
}
