//! Where rails cross, and which goes over.

use super::Rail;
use crate::geometry::geom::{Path, P};

/// For each rail, the places along it (as distances) where it crosses a rail, and whether it goes
/// over there. Walking the rails in order, the crossings met alternate over and under; a crossing
/// met the second time takes the other.
pub(super) fn weave_crossings(rails: &[Path]) -> Vec<Vec<(f64, bool)>> {
    let rs: Vec<Rail> = rails.iter().map(Rail::new).collect();
    // Every crossing: (rail, distance along it, other rail, distance along that).
    let mut found: Vec<(usize, f64, usize, f64)> = Vec::new();
    for i in 0..rs.len() {
        for j in i..rs.len() {
            for si in 0..rs[i].pts.len() - 1 {
                for sj in 0..rs[j].pts.len() - 1 {
                    if i == j && sj <= si + 1 {
                        continue;
                    }
                    if i == j && rs[i].closed && si == 0 && sj == rs[i].pts.len() - 2 {
                        continue;
                    }
                    let (a, b, c, d) = (rs[i].pts[si], rs[i].pts[si + 1], rs[j].pts[sj], rs[j].pts[sj + 1]);
                    if let Some((t, u)) = segments_cross(a, b, c, d) {
                        let da = rs[i].along[si] + t * (rs[i].along[si + 1] - rs[i].along[si]);
                        let db = rs[j].along[sj] + u * (rs[j].along[sj + 1] - rs[j].along[sj]);
                        found.push((i, da, j, db));
                    }
                }
            }
        }
    }
    let mut out: Vec<Vec<(f64, bool)>> = vec![Vec::new(); rs.len()];
    let mut decided: Vec<Option<bool>> = vec![None; found.len()];
    for (rail, crossings) in out.iter_mut().enumerate() {
        let mut meets: Vec<(f64, usize, bool)> = Vec::new();
        for (k, f) in found.iter().enumerate() {
            if f.0 == rail {
                meets.push((f.1, k, true));
            }
            if f.2 == rail {
                meets.push((f.3, k, false));
            }
        }
        meets.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut next_over = true;
        for (at, k, first_side) in meets {
            let over = match decided[k] {
                // The other strand already passed here: this one goes the other way.
                Some(other_over) => !other_over,
                None => {
                    decided[k] = Some(next_over);
                    next_over
                }
            };
            let _ = first_side;
            crossings.push((at, over));
            next_over = !over;
        }
    }
    out
}

/// Where two segments cross, as shares along each.
fn segments_cross(a: P, b: P, c: P, d: P) -> Option<(f64, f64)> {
    let r = [b[0] - a[0], b[1] - a[1]];
    let s = [d[0] - c[0], d[1] - c[1]];
    let den = r[0] * s[1] - r[1] * s[0];
    if den.abs() < crate::geometry::geom::NIL {
        return None;
    }
    let q = [c[0] - a[0], c[1] - a[1]];
    let t = (q[0] * s[1] - q[1] * s[0]) / den;
    let u = (q[0] * r[1] - q[1] * r[0]) / den;
    let within = |v: f64| v > crate::geometry::geom::ROUNDING && v < 1.0 - crate::geometry::geom::ROUNDING;
    (within(t) && within(u)).then_some((t, u))
}
