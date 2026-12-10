//! `Pieces`: the edges of a part's faces, cut where they meet, so each stretch is sketched once.

use super::curve::{curves, open_curves, Curve};
use super::edge_net::EdgeNet;
use super::number;
use super::welding::{edges_with_faces, welded_loops};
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
        let (points, welded) = welded_loops(faces);
        let net = EdgeNet::of(edges_with_faces(&points, &welded));
        let places = |chain: &[usize]| -> Vec<P> { chain.iter().map(|i| points[*i]).collect() };
        let mut used: std::collections::HashSet<(usize, usize)> = std::collections::HashSet::new();
        let mut pieces = Vec::new();
        for (chain, faces) in net.open_chains(&mut used) {
            pieces.push((open_curves(&places(&chain)), faces));
        }
        // What is left are loops nothing meets: each drawn whole.
        for (chain, faces) in net.whole_loops(&mut used) {
            pieces.push((curves(&places(&chain)), faces));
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
