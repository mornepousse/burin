//! A panel's outline from its four edges: each edge's fingers end to end round the panel, then every
//! inside corner cleared for the cutter. The box's panels are traced this way, and so are the jointed
//! pieces of the things to make.

use super::edge::Edge;
use super::nut::TSlot;
use super::spec::BoxSpec;
use crate::geom::{corner_points, FilletKind, P};

/// Along each of a panel's four edges, bottom, right, top and left, and into the panel from it.
const WAYS: [(P, P); 4] = [([1.0, 0.0], [0.0, 1.0]), ([0.0, 1.0], [-1.0, 0.0]), ([-1.0, 0.0], [0.0, -1.0]), ([0.0, -1.0], [1.0, 0.0])];

/// The closed outline, anticlockwise from the origin, of a panel whose four edges, bottom, right, top
/// and left, are `edges`: fingers `play` narrower than their gaps, and every inside corner cleared by
/// a relief of radius `relief`. With `nut`, a T-shaped slot for a nut goes into the middle of each gap.
pub(crate) fn traced(edges: &[Edge; 4], play: f64, relief: f64, nut: Option<&TSlot>) -> Vec<P> {
    finished(&jointed(edges, play, nut), relief)
}

/// The same as [`traced`], with `trim` taken to the outline, fingers and all, before its inside corners are
/// cleared: a panel whose top is cut slanted or in stairs.
pub(crate) fn traced_trimmed(edges: &[Edge; 4], play: f64, relief: f64, nut: Option<&TSlot>, trim: impl FnOnce(&[P]) -> Vec<P>) -> Vec<P> {
    finished(&trim(&jointed(edges, play, nut)), relief)
}

/// The closed outline of a panel whose four edges are `edges`, its corners not yet cleared: each
/// edge's fingers with `play`, and with `nut` a T-shaped slot in the middle of each gap.
pub(super) fn jointed(edges: &[Edge; 4], play: f64, nut: Option<&TSlot>) -> Vec<P> {
    let mut outline: Vec<P> = Vec::new();
    for i in 0..4 {
        let start = BoxSpec::corner(&edges[(i + 3) % 4], &edges[i]);
        let end = BoxSpec::corner(&edges[i], &edges[(i + 1) % 4]);
        for at in edges[i].profile(play, start, end, nut) {
            let p = on_edge(edges, i, at);
            if !outline.last().is_some_and(|q| same(*q, p)) {
                outline.push(p);
            }
        }
    }
    if outline.len() > 1 && outline.first().zip(outline.last()).is_some_and(|(a, b)| same(*a, *b)) {
        outline.pop();
    }
    outline
}

/// The point of the panel whose edges are `edges` that is `along` its edge `i` and `depth` into the
/// panel from it.
pub(crate) fn on_edge(edges: &[Edge; 4], i: usize, [along, depth]: [f64; 2]) -> P {
    let (w, h) = (edges[0].length(), edges[1].length());
    let corners: [P; 4] = [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]];
    let (c, (u, v)) = (corners[i % 4], WAYS[i % 4]);
    [c[0] + u[0] * along + v[0] * depth, c[1] + u[1] * along + v[1] * depth]
}

/// The closed anticlockwise outline without its straight-through points, every inside corner cleared
/// by a relief of radius `relief`.
pub(crate) fn finished(outline: &[P], relief: f64) -> Vec<P> {
    cleared(&straightened(outline), relief)
}

/// Whether two points are one.
fn same(a: P, b: P) -> bool {
    (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9
}

/// The closed outline without the points that lie straight between their neighbours.
pub(crate) fn straightened(pts: &[P]) -> Vec<P> {
    let n = pts.len();
    (0..n)
        .filter(|&i| {
            let (a, c, b) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
            ((c[0] - a[0]) * (b[1] - c[1]) - (c[1] - a[1]) * (b[0] - c[0])).abs() > 1e-9
        })
        .map(|i| pts[i])
        .collect()
}

/// The closed anticlockwise outline with every inside corner cleared by a dog-bone of radius `r`,
/// so a round cutter going round the outside leaves the corner square for the finger that goes in.
pub(super) fn cleared(pts: &[P], r: f64) -> Vec<P> {
    let n = pts.len();
    if r <= 0.0 {
        return pts.to_vec();
    }
    let mut out = Vec::with_capacity(n * 4);
    for i in 0..n {
        let (a, c, b) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
        // Turning right on an anticlockwise outline: an inside corner.
        let inside = (c[0] - a[0]) * (b[1] - c[1]) - (c[1] - a[1]) * (b[0] - c[0]) < 0.0;
        match corner_points(a, c, b, r, FilletKind::DogBone, true).filter(|_| inside) {
            Some(bone) => out.extend(bone),
            None => out.push(c),
        }
    }
    out
}
