//! Writing the solved points back into the shapes: arcs stay arcs, and curves follow the points beside them.

use super::body::arc_fit_path;
use super::constraint::Constraint;
use super::vars::{Key, Vars, CENTRE};
use crate::geom::as_circle;
use crate::geom::{self, Path, P};
use crate::ui::app::*;
use crate::ui::drawing::types::Elem;

/// A point, centre or radius that moved less than this, in job units, is left as it was.
const UNMOVED: f64 = 1e-9;

/// Writes the solved points back; returns whether any shape actually changed.
pub(super) fn write_back(doc: &mut Doc, x: &Vars, rules: &[Constraint]) -> bool {
    let mut changed = false;
    let arc_ids: Vec<u64> = x.arc_ends.iter().map(|e| e.0).collect();
    let held = points_held(doc, rules);
    for v in &mut doc.vectors {
        let id = v.id;
        let moved = if arc_ids.contains(&id) {
            write_arcs(v, x)
        } else if x.index.contains_key(&(id, CENTRE, 0)) {
            write_whole_shape(v, x)
        } else {
            write_points(v, x, &held)
        };
        if moved {
            changed = true;
        }
    }
    changed
}

/// The points rules hold on to; the rest of a curve follows them.
fn points_held(doc: &Doc, rules: &[Constraint]) -> std::collections::HashSet<Key> {
    let mut held: std::collections::HashSet<Key> = std::collections::HashSet::new();
    for e in rules.iter().flat_map(|c| c.items.iter()) {
        match *e {
            Elem::Node { v, path, node } => {
                held.insert((v, path, node));
            }
            Elem::Seg { v, path, seg } => {
                let n = doc.vectors.iter().find(|x| x.id == v).and_then(|x| x.paths.get(path)).map_or(1, |p| p.pts.len());
                held.insert((v, path, seg));
                held.insert((v, path, (seg + 1) % n));
            }
            _ => {}
        }
    }
    held
}

/// Arcs of one circle: each is redrawn on the solved circle between its solved ends. True when any moved.
fn write_arcs(v: &mut Vector, x: &Vars) -> bool {
    let id = v.id;
    let c = x.pts[x.index[&(id, CENTRE, 0)]];
    let r = x.radius[&id].0;
    let mut moved = false;
    for (pi, path) in v.paths.iter_mut().enumerate() {
        let n = path.pts.len();
        let (a, b) = (x.pts[x.index[&(id, pi, 0)]], x.pts[x.index[&(id, pi, n - 1)]]);
        if (path.pts[0][0] - a[0]).abs()
            + (path.pts[0][1] - a[1]).abs()
            + (path.pts[n - 1][0] - b[0]).abs()
            + (path.pts[n - 1][1] - b[1]).abs()
            <= UNMOVED
            && arc_fit_path(path).is_some_and(|(oc, or)| (oc[0] - c[0]).abs() + (oc[1] - c[1]).abs() + (or - r).abs() <= UNMOVED)
        {
            continue;
        }
        path.pts = arc_points(&path.pts, c, r, a, b);
        moved = true;
    }
    if moved {
        v.prim = Prim::Free;
    }
    moved
}

/// A circle is drawn again at its solved centre and radius; a shape that moves whole is shifted
/// to its solved centre. True when it changed.
fn write_whole_shape(v: &mut Vector, x: &Vars) -> bool {
    let id = v.id;
    let c = x.pts[x.index[&(id, CENTRE, 0)]];
    if let Some((r, _)) = x.radius.get(&id) {
        let (old_c, old_r) = as_circle(&v.paths[0]).unwrap_or((c, *r));
        if (old_c[0] - c[0]).abs() + (old_c[1] - c[1]).abs() + (old_r - r).abs() > UNMOVED {
            v.paths = vec![Path::closed(geom::circle(c, *r))];
            v.prim = Prim::Circle { c, r: *r };
            return true;
        }
    } else if let Some((lo, hi)) = geom::bbox(&v.paths) {
        let (dx, dy) = (c[0] - (lo[0] + hi[0]) / 2.0, c[1] - (lo[1] + hi[1]) / 2.0);
        if dx.abs() + dy.abs() > UNMOVED {
            for p in v.paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
                p[0] += dx;
                p[1] += dy;
            }
            v.prim.translate(dx, dy);
            return true;
        }
    }
    false
}

/// A shape whose points move one by one: each takes its solved place, and the curved stretches
/// between follow. True when any moved.
fn write_points(v: &mut Vector, x: &Vars, held: &std::collections::HashSet<Key>) -> bool {
    let id = v.id;
    let mut moved = false;
    for (pi, path) in v.paths.iter_mut().enumerate() {
        let old = path.pts.clone();
        let mut path_moved = false;
        for (ni, p) in path.pts.iter_mut().enumerate() {
            if let Some(i) = x.index.get(&(id, pi, ni)) {
                if (p[0] - x.pts[*i][0]).abs() + (p[1] - x.pts[*i][1]).abs() > UNMOVED {
                    *p = x.pts[*i];
                    path_moved = true;
                }
            }
        }
        if path_moved {
            let held_here: Vec<bool> = (0..old.len()).map(|n| held.contains(&(id, pi, n))).collect();
            carry_curves(&old, &mut path.pts, path.closed, &held_here);
            moved = true;
        }
    }
    if moved {
        v.prim = Prim::Free;
    }
    moved
}

/// An arc redrawn on circle `(c, r)` from `a` to `b`, turning the same way and with as many points.
fn arc_points(old: &[P], c: P, r: f64, a: P, b: P) -> Vec<P> {
    let tau = std::f64::consts::TAU;
    let old_c = arc_fit_path(&Path::open(old.to_vec())).map_or(c, |f| f.0);
    let angle = |p: P, o: P| (p[1] - o[1]).atan2(p[0] - o[0]);
    let mut old_sweep = 0.0;
    for w in old.windows(2) {
        let mut d = angle(w[1], old_c) - angle(w[0], old_c);
        d -= tau * (d / tau).round();
        old_sweep += d;
    }
    let start = angle(a, c);
    let mut sweep = (angle(b, c) - start).rem_euclid(tau);
    if old_sweep < 0.0 {
        sweep -= tau;
    }
    let n = old.len();
    let mut pts: Vec<P> = (0..n)
        .map(|i| {
            let t = start + sweep * i as f64 / (n - 1) as f64;
            [c[0] + r * t.cos(), c[1] + r * t.sin()]
        })
        .collect();
    pts[0] = a;
    pts[n - 1] = b;
    pts
}

/// Curved stretches no rule holds keep their shape: they move and turn with the points beside them.
fn carry_curves(old: &[P], pts: &mut [P], closed: bool, held: &[bool]) {
    let n = old.len();
    if n < 4 {
        return;
    }
    let bends = |i: usize| -> bool {
        if !closed && (i == 0 || i == n - 1) {
            return true;
        }
        let (a, b, c) = (old[(i + n - 1) % n], old[i], old[(i + 1) % n]);
        let (u, v) = ((b[1] - a[1]).atan2(b[0] - a[0]), (c[1] - b[1]).atan2(c[0] - b[0]));
        let mut d = (v - u).abs();
        if d > std::f64::consts::PI {
            d = std::f64::consts::TAU - d;
        }
        d > 0.5
    };
    let anchors: Vec<usize> = (0..n).filter(|i| held[*i] || bends(*i)).collect();
    if anchors.len() < 2 {
        return;
    }
    let count = if closed { anchors.len() } else { anchors.len() - 1 };
    for k in 0..count {
        let (a, b) = (anchors[k], anchors[(k + 1) % anchors.len()]);
        let span = (b + n - a) % n;
        if span < 3 {
            continue;
        }
        let (oa, ob, na, nb) = (old[a], old[b], pts[a], pts[b]);
        let (ox, oy) = (ob[0] - oa[0], ob[1] - oa[1]);
        let (nx, ny) = (nb[0] - na[0], nb[1] - na[1]);
        let len = ox * ox + oy * oy;
        if len < 1e-18 {
            continue;
        }
        // The turn and stretch that carries the old ends onto the new ones.
        let (zr, zi) = ((nx * ox + ny * oy) / len, (ny * ox - nx * oy) / len);
        for s in 1..span {
            let i = (a + s) % n;
            let (px, py) = (old[i][0] - oa[0], old[i][1] - oa[1]);
            pts[i] = [na[0] + px * zr - py * zi, na[1] + px * zi + py * zr];
        }
    }
}
