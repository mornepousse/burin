//! The points picked with the node tool: which ones are still there, moving them, and the parts of
//! lines between them.

use crate::bezier::Anchor;
use crate::project::{Prim, Vector};
use crate::ui::app::*;
use crate::ui::drawing::curvefit::smoothing::has_rules;

/// The part of a shape's line between two picked points.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Part {
    pub id: u64,
    pub from: usize,
    /// Before `from` when the part goes past the start of a loop.
    pub to: usize,
}

/// The points of a shape's line that can be picked one by one: a curve's anchors, or the points
/// of a plain line, which are corners. None for a shape of several lines, a group, a text or a code.
pub(super) fn anchors_of(v: &Vector) -> Option<(Vec<Anchor>, bool)> {
    match (&v.prim, &v.paths[..]) {
        (Prim::Bezier { anchors, closed }, _) => Some((anchors.clone(), *closed)),
        (_, [line]) if is_plain(v) => Some((line.pts.iter().map(|p| Anchor::corner(*p)).collect(), line.closed)),
        _ => None,
    }
}

fn is_plain(v: &Vector) -> bool {
    v.paths.len() == 1
        && v.members.is_empty()
        && v.dimension.is_none()
        && v.on_curve.is_none()
        && !matches!(v.prim, Prim::Bezier { .. })
        && !v.prim.is_words()
}

impl App {
    /// How many points of a shape can be picked. A plain line held by drawing rules has none: its
    /// points are moved one by one, with the rules.
    fn nodes_to_pick(&self, v: &Vector) -> usize {
        match &v.prim {
            Prim::Bezier { anchors, .. } => anchors.len(),
            _ if is_plain(v) && !has_rules(&self.work, v.id) => v.paths[0].pts.len(),
            _ => 0,
        }
    }

    /// The picked points still on a selected shape, as (shape, point).
    pub(crate) fn live_picked_nodes(&self) -> Vec<(u64, usize)> {
        self.work
            .selection
            .picked_nodes
            .iter()
            .copied()
            .filter(|(id, k)| {
                self.work.selection.shapes.contains(id) && self.work.doc.vectors.iter().any(|v| v.id == *id && *k < self.nodes_to_pick(v))
            })
            .collect()
    }

    /// Whether all the points of the chosen shapes are picked one by one.
    pub(in crate::ui::drawing) fn all_pickable(&self) -> bool {
        !self.work.selection.shapes.is_empty() && self.work.chosen_vectors().all(|v| self.nodes_to_pick(v) > 0)
    }

    /// The places of the points that can be picked, with their shape and number.
    pub(in crate::ui::drawing) fn pickable_points(&self) -> impl Iterator<Item = (u64, usize, crate::geom::P)> + '_ {
        self.work.chosen_vectors().flat_map(|v| {
            let plain = if matches!(v.prim, Prim::Bezier { .. }) || self.nodes_to_pick(v) == 0 { &[][..] } else { &v.paths[0].pts[..] };
            let anchors = if let Prim::Bezier { anchors, .. } = &v.prim { &anchors[..] } else { &[][..] };
            let places = anchors.iter().map(|a| a.at).chain(plain.iter().copied());
            places.enumerate().map(|(k, at)| (v.id, k, at))
        })
    }

    /// Moves the picked points by `d`, a curve's handles with them.
    pub(crate) fn move_picked_nodes(&mut self, d: crate::geom::P) {
        let picked = self.live_picked_nodes();
        for v in self.work.doc.vectors.iter_mut() {
            let mine: Vec<usize> = picked.iter().filter(|n| n.0 == v.id).map(|n| n.1).collect();
            if mine.is_empty() {
                continue;
            }
            if let Prim::Bezier { anchors, closed } = &mut v.prim {
                for k in mine {
                    let a = anchors[k];
                    crate::bezier::drag(&mut anchors[k], 0, [a.at[0] + d[0], a.at[1] + d[1]], false);
                }
                crate::bezier::refresh_smart(anchors, *closed);
                v.paths = v.prim.paths();
            } else {
                for k in mine {
                    let p = &mut v.paths[0].pts[k];
                    *p = [p[0] + d[0], p[1] + d[1]];
                }
                v.prim = Prim::Free;
            }
        }
    }

    /// Takes picked points out of a plain line, which stays straight where they were. How many
    /// went; a line keeps two points at least, a loop three.
    pub(super) fn delete_plain_points(v: &mut Vector, mine: &[usize]) -> usize {
        let least = if v.paths[0].closed { 3 } else { 2 };
        let mut gone = 0;
        for k in mine {
            if v.paths[0].pts.len() > least {
                v.paths[0].pts.remove(*k);
                gone += 1;
            }
        }
        v.prim = Prim::Free;
        gone
    }

    /// The parts of the lines the picked points mark: each run of three neighbours or more; or
    /// else what is between the picked points of a line, the short way on a loop.
    pub(crate) fn picked_parts(&self) -> Vec<Part> {
        if self.drawing.tool != Tool2::Nodes {
            return Vec::new();
        }
        let picked = self.live_picked_nodes();
        let mut out = Vec::new();
        for v in self.work.chosen_vectors() {
            let mut mine: Vec<usize> = picked.iter().filter(|n| n.0 == v.id).map(|n| n.1).collect();
            mine.sort_unstable();
            mine.dedup();
            if mine.len() < 2 || has_rules(&self.work, v.id) {
                continue;
            }
            if let Some((anchors, closed)) = anchors_of(v) {
                out.extend(parts_between(&anchors, closed, &mine).into_iter().map(|(from, to)| Part { id: v.id, from, to }));
            }
        }
        out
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
                crate::geom::polyline_length(&crate::bezier::part_points(anchors, true, picked[k], to))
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
