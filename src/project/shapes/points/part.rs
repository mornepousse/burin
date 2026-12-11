//! Part of a line, between two of its points.

use crate::geometry::bezier::{self, Anchor};
use crate::geometry::geom::{self, P};
use crate::project::{shapes::Shapes, Vector};

/// The part of a shape's line between two of its points.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    pub id: u64,
    pub from: usize,
    /// Before `from` when the part goes past the start of a loop.
    pub to: usize,
}

impl Part {
    /// The parts of a shape's line that points picked on it mark: each run of three neighbours or more;
    /// or else what is between them, the short way on a loop.
    pub fn marked(v: &Vector, mut picked: Vec<usize>) -> Vec<Part> {
        picked.sort_unstable();
        picked.dedup();
        if picked.len() < 2 {
            return Vec::new();
        }
        let Some((anchors, closed)) = v.anchors() else { return Vec::new() };
        parts_between(&anchors, closed, &picked).into_iter().map(|(from, to)| Part { id: v.id, from, to }).collect()
    }

    /// The part's line.
    pub fn line(self, shapes: &Shapes) -> Option<Vec<P>> {
        let (anchors, closed) = shapes.iter().find(|v| v.id == self.id)?.anchors()?;
        Some(bezier::part_points(&anchors, closed, self.from, self.to))
    }

    /// How many points the part has between its ends.
    pub fn points_inside(self, shapes: &Shapes) -> usize {
        let n = shapes.iter().find(|v| v.id == self.id).and_then(Vector::anchors).map_or(0, |a| a.0.len());
        if self.to > self.from {
            self.to - self.from - 1
        } else {
            (n + self.to - self.from).saturating_sub(1)
        }
    }
}

/// What changing parts of lines makes: the lines anew, by shape, and what there is to say of the last
/// part changed, if any was.
pub struct PartsChanged<T> {
    pub lines: Vec<(u64, Vec<Anchor>, bool)>,
    pub said: Option<T>,
}

impl<T> PartsChanged<T> {
    /// Changes these parts, each as `change` does: from a line's points, whether it's a loop, and the
    /// points the part goes from and to, the points anew.
    pub fn of(
        shapes: &Shapes,
        mut parts: Vec<Part>,
        change: impl Fn(&[Anchor], bool, (usize, usize)) -> Option<(Vec<Anchor>, T)>,
    ) -> PartsChanged<T> {
        // A loop's points are numbered anew from a part that goes past its start: that one last.
        parts.sort_by_key(|p| (p.to > p.from, p.from));
        let mut said = None;
        let mut lines: Vec<(u64, Vec<Anchor>, bool)> = Vec::new();
        let as_drawn = |id: u64| shapes.iter().find(|v| v.id == id).and_then(Vector::anchors);
        while let Some(part) = parts.pop() {
            let known = lines.iter().position(|c| c.0 == part.id);
            let Some((anchors, closed)) = (match known {
                Some(k) => Some((lines[k].1.clone(), lines[k].2)),
                None => as_drawn(part.id),
            }) else {
                continue;
            };
            let had = as_drawn(part.id).map_or(anchors.len(), |a| a.0.len());
            // Points further along may have gone already: a part past the start starts after them.
            let from = if part.to > part.from { part.from } else { part.from + anchors.len() - had };
            let Some((new, words)) = change(&anchors, closed, (from, part.to)) else { continue };
            said = Some(words);
            match known {
                Some(k) => lines[k].1 = new,
                None => lines.push((part.id, new, closed)),
            }
        }
        PartsChanged { lines, said }
    }
}

/// The parts of one line its picked points mark, as the points they go from and to.
fn parts_between(anchors: &[Anchor], closed: bool, picked: &[usize]) -> Vec<(usize, usize)> {
    let n = anchors.len();
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for &k in picked {
        match runs.last_mut() {
            Some(r) if r.1 + 1 == k => r.1 = k,
            _ => runs.push((k, k)),
        }
    }
    // A loop's last point is beside its first.
    if closed && runs.len() > 1 && runs[0].0 == 0 && runs[runs.len() - 1].1 == n - 1 {
        // More than one, checked just above.
        let last = runs.pop().unwrap();
        runs[0].0 = last.0;
    }
    if picked.len() == n && closed {
        return vec![(0, 0)];
    }
    let count = |r: &(usize, usize)| (r.1 + n - r.0) % n + 1;
    if runs.iter().any(|r| count(r) >= 3) {
        runs.retain(|r| count(r) >= 3);
        return runs;
    }
    if !closed {
        return vec![(picked[0], picked[picked.len() - 1])];
    }
    // Round a loop: all but the longest way between two picked points.
    let longest = (0..picked.len())
        .max_by(|a, b| {
            let way = |k: usize| {
                let to = picked[(k + 1) % picked.len()];
                geom::polyline_length(&bezier::part_points(anchors, true, picked[k], to))
            };
            way(*a).total_cmp(&way(*b))
        })
        .unwrap_or(0);
    vec![(picked[(longest + 1) % picked.len()], picked[longest])]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picked_points_mark_the_part_between_them() {
        // A loop of eight points, 10 apart.
        let loop_: Vec<Anchor> = [[0.0, 0.0], [10.0, 0.0], [20.0, 0.0], [20.0, 10.0], [20.0, 20.0], [10.0, 20.0], [0.0, 20.0], [0.0, 10.0]]
            .map(Anchor::corner)
            .to_vec();
        let parts = |closed, picked: &[usize]| parts_between(&loop_, closed, picked);
        assert_eq!(parts(true, &[1, 3]), [(1, 3)], "the short way");
        assert_eq!(parts(true, &[0, 6]), [(6, 0)], "past the start");
        assert_eq!(parts(true, &[0, 2, 5]), [(0, 5)], "past the one between");
        assert_eq!(parts(true, &[0, 1, 7]), [(7, 1)], "a run over the start");
        assert_eq!(parts(true, &[0, 1, 2, 4, 5, 6]), [(0, 2), (4, 6)], "two runs");
        assert_eq!(parts(true, &[0, 1, 2, 3, 4, 5, 6, 7]), [(0, 0)], "all of it");
        assert_eq!(parts(false, &[1, 6]), [(1, 6)]);
        assert_eq!(parts(false, &[0, 7]), [(0, 7)]);
    }
}
