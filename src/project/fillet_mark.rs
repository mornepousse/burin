//! Fillets remembered: each corner rounded with Create Fillets keeps what it was, so a second click
//! on it puts the corner back, or rounds it again another way when another kind or radius is set,
//! even long after (it's saved with the job, and still found when the shape has been moved).

use super::list::works_as_a_list;
use crate::geometry::geom::{FilletKind, P};
use crate::project::{Prim, Sight, Vector};
use serde::{Deserialize, Serialize};

/// Points this close, in job units, count as the same.
const SAME_POINT: f64 = 1e-6;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FilletMark {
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
    pub fn between(vector: u64, path: usize, old: &[P], new: &[P], kind: FilletKind, radius: f64) -> Option<Self> {
        let same = |a: P, b: P| (a[0] - b[0]).abs() < SAME_POINT && (a[1] - b[1]).abs() < SAME_POINT;
        let before = old.iter().zip(new).take_while(|(a, b)| same(**a, **b)).count();
        let most = old.len().min(new.len()) - before;
        let after = old.iter().rev().zip(new.iter().rev()).take(most).take_while(|(a, b)| same(**a, **b)).count();
        let (was, now) = (old[before..old.len() - after].to_vec(), new[before..new.len() - after].to_vec());
        (!now.is_empty()).then_some(FilletMark { vector, path, was, now, kind, radius })
    }

    /// Where its rounded corner is now: the shape, the first of its points along the line,
    /// and how far the shape has been moved since.
    pub fn place_in(&self, shapes: &[Vector]) -> Option<(usize, usize, P)> {
        let vi = shapes.iter().position(|v| v.id == self.vector)?;
        let path = shapes[vi].paths.get(self.path)?;
        let (pts, n) = (&path.pts, path.pts.len());
        if self.now.len() > n {
            return None;
        }
        'start: for k in 0..n {
            let d = [pts[k][0] - self.now[0][0], pts[k][1] - self.now[0][1]];
            for (j, q) in self.now.iter().enumerate().skip(1) {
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
}

/// The fillets remembered.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Fillets(Vec<FilletMark>);

works_as_a_list!(Fillets of FilletMark);

impl Fillets {
    /// The rounded corner under `at` (within `reach`), by its place in the list of marks.
    pub fn at(&self, shapes: &[Vector], sight: Sight, at: P, reach: f64) -> Option<usize> {
        let mut best: Option<(f64, usize)> = None;
        for (i, m) in self.iter().enumerate() {
            let Some((vi, _, d)) = m.place_in(shapes) else { continue };
            if !sight.can_pick(&shapes[vi]) {
                continue;
            }
            let moved: Vec<P> = m.now.iter().chain(m.was.iter()).map(|p| [p[0] + d[0], p[1] + d[1]]).collect();
            let near = moved.iter().map(|p| (p[0] - at[0]).hypot(p[1] - at[1])).fold(f64::MAX, f64::min);
            let along = m
                .now
                .windows(2)
                .map(|w| crate::geometry::geom::dist2_seg(at, [w[0][0] + d[0], w[0][1] + d[1]], [w[1][0] + d[0], w[1][1] + d[1]]).sqrt())
                .fold(f64::MAX, f64::min);
            let gap = near.min(along);
            if gap <= reach && best.is_none_or(|b| gap < b.0) {
                best = Some((gap, i));
            }
        }
        best.map(|(_, i)| i)
    }

    /// What putting mark `m`'s corner back would draw: the line through it as it was.
    pub fn preview(&self, shapes: &[Vector], m: usize, at: P) -> Option<(P, Option<Vec<P>>)> {
        let mark = self.get(m)?;
        let (vi, k, d) = mark.place_in(shapes)?;
        let path = &shapes[vi].paths[mark.path];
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
    pub fn put_corner_back(&mut self, shapes: &mut [Vector], m: usize) -> Option<P> {
        let mark = self.get(m)?.clone();
        let (vi, k, d) = mark.place_in(shapes)?;
        let was: Vec<P> = mark.was.iter().map(|p| [p[0] + d[0], p[1] + d[1]]).collect();
        let v = &mut shapes[vi];
        let path = &mut v.paths[mark.path];
        // Taken from the start of the line, so a rounded corner across its first point comes back too.
        // Then turned back, so the line starts where it did.
        path.pts.rotate_left(k);
        path.pts.splice(0..mark.now.len(), was.iter().copied());
        path.pts.rotate_right(k);
        v.prim = Prim::Free;
        self.remove(m);
        was.first().copied()
    }
}
