//! `Pieces`: the edges of a part's faces, cut where they meet, so each stretch is sketched once.

use super::curve::{curves, open_curves, Curve};
use super::number;
use crate::geom::P;
use crate::model3d::solid::Shapes;
use serde_json::{json, Value};

/// The edges of several faces, welded where they meet and cut into pieces at every point where
/// more than two edges meet or the faces an edge bounds change, each piece fitted with its curves.
pub(super) struct Pieces {
    /// Each piece's curves, and the faces it bounds (bit k for face k).
    pieces: Vec<(Vec<Curve>, u64)>,
}

impl Pieces {
    pub(super) fn of(faces: &[&Shapes]) -> Pieces {
        // Points closer than a thousandth are one: the faces come from separate boolean
        // operations, which may round a shared point differently.
        let mut points: Vec<P> = Vec::new();
        let mut grid: std::collections::HashMap<(i64, i64), Vec<usize>> = std::collections::HashMap::new();
        let mut weld = |p: P| -> usize {
            let cell = ((p[0] / 1e-3).floor() as i64, (p[1] / 1e-3).floor() as i64);
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for &i in grid.get(&(cell.0 + dx, cell.1 + dy)).into_iter().flatten() {
                        if (points[i][0] - p[0]).hypot(points[i][1] - p[1]) <= 1e-3 {
                            return i;
                        }
                    }
                }
            }
            points.push(p);
            grid.entry(cell).or_default().push(points.len() - 1);
            points.len() - 1
        };
        let welded: Vec<(usize, Vec<usize>)> = faces
            .iter()
            .enumerate()
            .take(64)
            .flat_map(|(f, face)| face.iter().flatten().map(move |l| (f, l)))
            .map(|(f, l)| (f, l.iter().map(|p| weld(*p)).collect()))
            .collect();
        // A point of one outline lying on another's edge splits that edge there: a pocket
        // running along the part's edge meets it between the edge's own points, and both must
        // draw that stretch as the same piece.
        let mut coarse: std::collections::HashMap<(i64, i64), Vec<usize>> = std::collections::HashMap::new();
        for (i, p) in points.iter().enumerate() {
            coarse.entry(((p[0] / 0.5).floor() as i64, (p[1] / 0.5).floor() as i64)).or_default().push(i);
        }
        let split = |ids: &[usize]| -> Vec<usize> {
            let mut out = Vec::with_capacity(ids.len());
            for k in 0..ids.len() {
                let (a, b) = (ids[k], ids[(k + 1) % ids.len()]);
                out.push(a);
                let (pa, pb) = (points[a], points[b]);
                let (dx, dy) = (pb[0] - pa[0], pb[1] - pa[1]);
                let len2 = dx * dx + dy * dy;
                if len2 < crate::geom::NIL {
                    continue;
                }
                let steps = (len2.sqrt() / 0.5).ceil() as usize;
                let mut cells: Vec<(i64, i64)> = Vec::new();
                for t in 0..=steps {
                    let q = [pa[0] + dx * t as f64 / steps.max(1) as f64, pa[1] + dy * t as f64 / steps.max(1) as f64];
                    let c = ((q[0] / 0.5).floor() as i64, (q[1] / 0.5).floor() as i64);
                    for ox in -1..=1 {
                        for oy in -1..=1 {
                            cells.push((c.0 + ox, c.1 + oy));
                        }
                    }
                }
                cells.sort_unstable();
                cells.dedup();
                let mut on: Vec<(f64, usize)> = cells
                    .iter()
                    .filter_map(|c| coarse.get(c))
                    .flatten()
                    .copied()
                    .filter(|&v| v != a && v != b)
                    .filter_map(|v| {
                        let q = points[v];
                        let t = ((q[0] - pa[0]) * dx + (q[1] - pa[1]) * dy) / len2;
                        (t > 0.0 && t < 1.0 && crate::geom::dist2_seg(q, pa, pb) <= crate::geom::NEAR).then_some((t, v))
                    })
                    .collect();
                on.sort_by(|x, y| x.0.total_cmp(&y.0));
                on.dedup_by_key(|x| x.1);
                out.extend(on.into_iter().map(|(_, v)| v));
            }
            // No spikes: an edge run out and straight back bounds nothing.
            loop {
                let n = out.len();
                let Some(k) = (0..n).find(|&k| n >= 3 && (out[(k + n - 1) % n] == out[(k + 1) % n] || out[k] == out[(k + 1) % n])) else {
                    break;
                };
                if out[k] == out[(k + 1) % n] {
                    out.remove(k);
                } else {
                    out.remove((k + 1) % n);
                    let k = if (k + 1) % n < k { k - 1 } else { k };
                    out.remove(k);
                }
            }
            out
        };
        // Each edge with the faces it bounds.
        let mut edges: std::collections::BTreeMap<(usize, usize), u64> = std::collections::BTreeMap::new();
        for (f, ids) in &welded {
            let f = *f;
            {
                let ids = split(ids);
                if ids.len() < 3 {
                    continue;
                }
                for k in 0..ids.len() {
                    let (a, b) = (ids[k], ids[(k + 1) % ids.len()]);
                    if a != b {
                        *edges.entry((a.min(b), a.max(b))).or_default() |= 1 << f;
                    }
                }
            }
        }
        let mut around: std::collections::HashMap<usize, Vec<usize>> = std::collections::HashMap::new();
        for &(a, b) in edges.keys() {
            around.entry(a).or_default().push(b);
            around.entry(b).or_default().push(a);
        }
        let key = |a: usize, b: usize| (a.min(b), a.max(b));
        // A point a piece passes through: two edges, bounding the same faces.
        let inner = |v: usize| {
            let n = &around[&v];
            n.len() == 2 && edges[&key(v, n[0])] == edges[&key(v, n[1])]
        };
        let mut used: std::collections::HashSet<(usize, usize)> = std::collections::HashSet::new();
        let mut pieces = Vec::new();
        let walk = |from: usize, next: usize, used: &mut std::collections::HashSet<(usize, usize)>| -> Vec<usize> {
            let mut chain = vec![from, next];
            used.insert(key(from, next));
            let (mut prev, mut at) = (from, next);
            while at != from && inner(at) {
                let Some(&n) = around[&at].iter().find(|n| **n != prev && !used.contains(&key(at, **n))) else { break };
                used.insert(key(at, n));
                chain.push(n);
                prev = at;
                at = n;
            }
            chain
        };
        let mut ends: Vec<usize> = around.keys().copied().filter(|v| !inner(*v)).collect();
        ends.sort_unstable();
        for v in ends {
            for n in around[&v].clone() {
                if !used.contains(&key(v, n)) {
                    let chain = walk(v, n, &mut used);
                    let faces = edges[&key(chain[0], chain[1])];
                    let pts: Vec<P> = chain.iter().map(|i| points[*i]).collect();
                    pieces.push((open_curves(&pts), faces));
                }
            }
        }
        // What is left are loops nothing meets: each drawn whole.
        let rest: Vec<(usize, usize)> = edges.keys().copied().filter(|e| !used.contains(e)).collect();
        for (a, b) in rest {
            if used.contains(&key(a, b)) {
                continue;
            }
            let mut chain = walk(a, b, &mut used);
            if chain.last() == chain.first() {
                chain.pop();
            }
            let faces = edges[&key(chain[0], chain[1])];
            let pts: Vec<P> = chain.iter().map(|i| points[*i]).collect();
            pieces.push((curves(&pts), faces));
        }
        Pieces { pieces }
    }

    /// A sketch on the XY plane of face `f`'s edges: whole circles as circles, runs of points on
    /// one circle as arcs, the rest as lines.
    pub(super) fn sketch(&self, commands: &mut Vec<Value>, f: usize, scale: f64) {
        let point = |p: P| json!([number(p[0] * scale), number(p[1] * scale)]);
        commands.push(json!({"command": "sketch.create", "params": {"plane": "XY"}}));
        for (curves, faces) in &self.pieces {
            if faces & (1 << f) == 0 {
                continue;
            }
            for curve in curves {
                commands.push(match curve {
                    Curve::Circle(c) => json!({"command": "sketch.circle.center", "params": {"center": point(c.c), "diameter": number(scale * 2.0 * c.r)}}),
                    Curve::Arc(a, through, b) => json!({"command": "sketch.arc.three_point", "params": {"start": point(*a), "end": point(*b), "through": point(*through)}}),
                    Curve::Lines(pts) => json!({"command": "sketch.line", "params": {"points": pts.iter().map(|p| point(*p)).collect::<Vec<_>>()}}),
                });
            }
        }
        commands.push(json!({"command": "sketch.finish", "params": {}}));
    }
}
