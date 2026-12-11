//! Which circle each edge of a part runs along, and where edges end.

use super::keys::{edge_key, k2, kz, PointKey};
use super::{Flat, Ring};
use crate::geometry::geom::{ring_arcs, Circle, P};
use std::collections::{HashMap, HashSet};

/// An edge of the drawing, by its two ends, and the circle it runs along.
type EdgeCircles = HashMap<(PointKey, PointKey), usize>;
/// The places, each a height and a point, where edges end.
type Ends = HashSet<(i64, PointKey)>;
/// The edges meeting at each place, a height and a point.
type Meeting = HashMap<(i64, PointKey), HashSet<(PointKey, PointKey)>>;

/// Which circle each edge of the part runs along, and where edges end: an arc of the drawing is
/// one edge from where it meets something else to where it does again (a full circle in two
/// halves), every other edge one line.
pub(super) struct Arcs {
    pub(super) circles: Vec<Circle>,
    on: HashMap<(PointKey, PointKey), usize>,
    ends: std::collections::HashSet<(i64, PointKey)>,
    /// Arc ends put exactly on their circle.
    moved: HashMap<PointKey, P>,
}

impl Arcs {
    pub(super) fn find(flats: &[Flat], rings: &[Ring], tol: f64) -> Arcs {
        let (circles, on) = circles_along(rings, tol);
        let meeting = edges_meeting(flats, rings);
        let mut ends = arc_ends(&meeting, &on);
        same_ends_up_the_walls(rings, &mut ends);
        let moved = ends_on_circles(rings, &circles, &on);
        Arcs { circles, on, ends, moved }
    }
    pub(super) fn at(&self, p: P) -> P {
        self.moved.get(&k2(p)).copied().unwrap_or(p)
    }
    fn circle(&self, a: P, b: P) -> Option<usize> {
        self.on.get(&edge_key(k2(a), k2(b))).copied()
    }
    /// A closed loop at height `z` cut where its edges end: each piece's points and its circle.
    pub(super) fn pieces(&self, l: &[P], z: f64) -> Vec<(Vec<P>, Option<usize>)> {
        let n = l.len();
        let end = |p: P| self.ends.contains(&(kz(z), k2(p)));
        let first = (0..n).find(|i| end(l[*i])).unwrap_or(0);
        let mut out = Vec::new();
        let mut piece = vec![l[first]];
        for step in 1..=n {
            let p = l[(first + step) % n];
            piece.push(p);
            if end(p) || step == n {
                let circle = self.circle(piece[0], piece[1]);
                out.push((std::mem::replace(&mut piece, vec![p]), circle));
            }
        }
        out
    }
}

/// The circles the walls' outlines run along, and which circle each of their edges is on.
fn circles_along(rings: &[Ring], tol: f64) -> (Vec<Circle>, EdgeCircles) {
    let mut circles: Vec<Circle> = Vec::new();
    let mut on: HashMap<(PointKey, PointKey), usize> = HashMap::new();
    for ring in rings {
        let n = ring.pts.len();
        for (k, c) in ring_arcs(&ring.pts, tol).into_iter().enumerate() {
            let Some(c) = c else { continue };
            let id = match circles
                .iter()
                .position(|d| (d.c[0] - c.c[0]).hypot(d.c[1] - c.c[1]) <= tol * 2.0 && (d.r - c.r).abs() <= tol * 2.0)
            {
                Some(id) => id,
                None => {
                    circles.push(c);
                    circles.len() - 1
                }
            };
            on.entry(edge_key(k2(ring.pts[k]), k2(ring.pts[(k + 1) % n]))).or_insert(id);
        }
    }
    (circles, on)
}

/// Every edge at each height, from the faces and the walls' tops and feet.
fn edges_meeting(flats: &[Flat], rings: &[Ring]) -> Meeting {
    let mut meeting: HashMap<(i64, PointKey), std::collections::HashSet<(PointKey, PointKey)>> = HashMap::new();
    let mut add = |z: f64, l: &[P]| {
        for k in 0..l.len() {
            let (a, b) = (k2(l[k]), k2(l[(k + 1) % l.len()]));
            for v in [a, b] {
                meeting.entry((kz(z), v)).or_default().insert(edge_key(a, b));
            }
        }
    };
    for flat in flats {
        for l in &flat.loops {
            add(flat.z, l);
        }
    }
    for ring in rings {
        add(ring.low, &ring.pts);
        add(ring.top, &ring.pts);
    }
    meeting
}

/// Where edges end: wherever the two edges meeting aren't on one same circle.
fn arc_ends(meeting: &Meeting, on: &EdgeCircles) -> Ends {
    let mut ends = std::collections::HashSet::new();
    let mut bounds: HashMap<(usize, i64), (PointKey, PointKey)> = HashMap::new();
    for (&(z, v), edges) in meeting {
        let circles_here: Vec<Option<usize>> = edges.iter().map(|e| on.get(e).copied()).collect();
        if edges.len() != 2 || circles_here[0].is_none() || circles_here[0] != circles_here[1] {
            ends.insert((z, v));
        }
        for c in circles_here.into_iter().flatten() {
            let b = bounds.entry((c, z)).or_insert((v, v));
            b.0 = b.0.min(v);
            b.1 = b.1.max(v);
        }
    }
    // A whole circle is cut in two, so that no edge comes back on itself.
    for ((_, z), (lo, hi)) in bounds {
        ends.insert((z, lo));
        ends.insert((z, hi));
    }
    ends
}

/// A wall's top and foot end at the same places: an end at one height is one at the other,
/// and a wall all round at least twice.
fn same_ends_up_the_walls(rings: &[Ring], ends: &mut Ends) {
    loop {
        let mut changed = false;
        for ring in rings {
            let (lo, hi) = (kz(ring.low), kz(ring.top));
            for p in &ring.pts {
                let v = k2(*p);
                if ends.contains(&(lo, v)) != ends.contains(&(hi, v)) {
                    ends.insert((lo, v));
                    ends.insert((hi, v));
                    changed = true;
                }
            }
            if ring.pts.iter().filter(|p| ends.contains(&(hi, k2(**p)))).count() < 2 {
                for p in [ring.pts[0], ring.pts[ring.pts.len() / 2]] {
                    ends.insert((lo, k2(p)));
                    ends.insert((hi, k2(p)));
                }
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
}

/// The points of the walls that are on an arc, each put exactly on its circle.
fn ends_on_circles(rings: &[Ring], circles: &[Circle], on: &EdgeCircles) -> HashMap<PointKey, P> {
    let mut moved = HashMap::new();
    for ring in rings {
        let n = ring.pts.len();
        for (i, p) in ring.pts.iter().enumerate() {
            let v = k2(*p);
            if moved.contains_key(&v) {
                continue;
            }
            let circle = on.get(&edge_key(v, k2(ring.pts[(i + 1) % n]))).or_else(|| on.get(&edge_key(k2(ring.pts[(i + n - 1) % n]), v)));
            if let Some(&c) = circle {
                let c = circles[c];
                let (dx, dy) = (p[0] - c.c[0], p[1] - c.c[1]);
                let d = dx.hypot(dy).max(crate::geometry::geom::NIL);
                moved.insert(v, [c.c[0] + dx / d * c.r, c.c[1] + dy / d * c.r]);
            }
        }
    }
    moved
}
