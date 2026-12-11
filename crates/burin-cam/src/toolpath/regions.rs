//! Shapes sorted into sets that can be worked out on their own, and how near two shapes come.

use super::*;

/// Sorts closed shapes into sets that can be worked out on their own, each on a grid fitting just
/// that set, so a small hole on a big sheet isn't lost between the grid's points. Shapes go together
/// when their lines come within `reach`; with `nested`, also when one lies inside the other.
pub(super) fn regions(paths: &[Path], reach: f64, nested: bool) -> Vec<Vec<usize>> {
    let closed: Vec<usize> = (0..paths.len()).filter(|i| paths[*i].closed && paths[*i].pts.len() >= 3).collect();
    let boxes: Vec<Option<(P, P)>> = closed.iter().map(|i| bbox([&paths[*i]])).collect();
    let mut set: Vec<usize> = (0..closed.len()).collect();
    for i in 0..closed.len() {
        for j in i + 1..closed.len() {
            let (Some(a), Some(b)) = (boxes[i], boxes[j]) else { continue };
            let apart = a.0[0] > b.1[0] + reach || b.0[0] > a.1[0] + reach || a.0[1] > b.1[1] + reach || b.0[1] > a.1[1] + reach;
            if apart {
                continue;
            }
            let (ri, rj) = (set_root(&mut set, i), set_root(&mut set, j));
            if ri == rj {
                continue;
            }
            let (a_path, b_path) = (&paths[closed[i]], &paths[closed[j]]);
            let inside = nested
                && (inside_even_odd(std::slice::from_ref(a_path), b_path.pts[0])
                    || inside_even_odd(std::slice::from_ref(b_path), a_path.pts[0]));
            if inside || curves_within(a_path, b_path, reach) {
                set[ri] = rj;
            }
        }
    }
    let mut groups: Vec<(usize, Vec<usize>)> = Vec::new();
    for (k, &c) in closed.iter().enumerate() {
        let r = set_root(&mut set, k);
        match groups.iter_mut().find(|g| g.0 == r) {
            Some(g) => g.1.push(c),
            None => groups.push((r, vec![c])),
        }
    }
    groups.into_iter().map(|g| g.1).collect()
}

fn curves_within(a: &Path, b: &Path, limit: f64) -> bool {
    let spans = |p: &Path| -> Vec<(P, P)> { (0..p.pts.len()).map(|i| (p.pts[i], p.pts[(i + 1) % p.pts.len()])).collect() };
    let (sa, sb) = (spans(a), spans(b));
    a.pts.iter().any(|q| distance_to_path(*q, b) < limit)
        || b.pts.iter().any(|q| distance_to_path(*q, a) < limit)
        || sa.iter().any(|s| sb.iter().any(|r| segments_meet(s.0, s.1, r.0, r.1)))
}

pub(super) fn segments_meet(a: P, b: P, c: P, d: P) -> bool {
    let side = |p: P, q: P, r: P| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
    (side(a, b, c) > 0.0) != (side(a, b, d) > 0.0) && (side(c, d, a) > 0.0) != (side(c, d, b) > 0.0)
}

/// The member that names the set `k` is in, when `set[i]` is another member of `i`'s set, or `i`
/// itself for the one that names it. Shortens the way there as it goes.
pub(super) fn set_root(set: &mut [usize], mut k: usize) -> usize {
    while set[k] != k {
        set[k] = set[set[k]];
        k = set[k];
    }
    k
}

pub(super) fn distance_to_path(q: P, path: &Path) -> f64 {
    let n = path.pts.len();
    let spans = if path.closed { n } else { n.saturating_sub(1) };
    let mut best = path.pts.first().map_or(f64::MAX, |p| (p[0] - q[0]).hypot(p[1] - q[1]));
    for i in 0..spans {
        let (a, b) = (path.pts[i], path.pts[(i + 1) % n]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let t = (((q[0] - a[0]) * dx + (q[1] - a[1]) * dy) / (dx * dx + dy * dy).max(1e-18)).clamp(0.0, 1.0);
        best = best.min((a[0] + dx * t - q[0]).hypot(a[1] + dy * t - q[1]));
    }
    best
}
