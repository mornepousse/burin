//! Welding the outlines of several faces: points that are one, and edges split where another outline's point lies on them.

use burin_geometry::geom::regions::Shapes;
use burin_geometry::geom::P;

/// The faces' loops as numbers of welded points: the points, and each loop with the face it
/// belongs to (the first 64 faces).
pub fn welded_loops(faces: &[&Shapes]) -> (Vec<P>, Vec<(usize, Vec<usize>)>) {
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
    (points, welded)
}

/// Each edge of the welded loops with the faces it bounds (bit k for face k).
pub fn edges_with_faces(points: &[P], welded: &[(usize, Vec<usize>)]) -> std::collections::BTreeMap<(usize, usize), u64> {
    let coarse = coarse_cells(points);
    // Each edge with the faces it bounds.
    let mut edges: std::collections::BTreeMap<(usize, usize), u64> = std::collections::BTreeMap::new();
    for (f, ids) in welded {
        let f = *f;
        {
            let ids = split(ids, points, &coarse);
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
    edges
}

/// The points by cell of half a unit, to find those near an edge.
fn coarse_cells(points: &[P]) -> std::collections::HashMap<(i64, i64), Vec<usize>> {
    let mut coarse: std::collections::HashMap<(i64, i64), Vec<usize>> = std::collections::HashMap::new();
    for (i, p) in points.iter().enumerate() {
        coarse.entry(((p[0] / 0.5).floor() as i64, (p[1] / 0.5).floor() as i64)).or_default().push(i);
    }
    coarse
}

/// A point of one outline lying on another's edge splits that edge there: a pocket
/// running along the part's edge meets it between the edge's own points, and both must
/// draw that stretch as the same piece.
fn split(ids: &[usize], points: &[P], coarse: &std::collections::HashMap<(i64, i64), Vec<usize>>) -> Vec<usize> {
    let mut out = Vec::with_capacity(ids.len());
    for k in 0..ids.len() {
        let (a, b) = (ids[k], ids[(k + 1) % ids.len()]);
        out.push(a);
        out.extend(points_on_edge(a, b, points, coarse));
    }
    without_spikes(out)
}

/// The points that lie on the edge from `a` to `b`, between its ends, in their order along it.
fn points_on_edge(a: usize, b: usize, points: &[P], coarse: &std::collections::HashMap<(i64, i64), Vec<usize>>) -> Vec<usize> {
    let (pa, pb) = (points[a], points[b]);
    let (dx, dy) = (pb[0] - pa[0], pb[1] - pa[1]);
    let len2 = dx * dx + dy * dy;
    if len2 < burin_geometry::geom::NIL {
        return Vec::new();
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
            (t > 0.0 && t < 1.0 && burin_geometry::geom::dist2_seg(q, pa, pb) <= burin_geometry::geom::NEAR).then_some((t, v))
        })
        .collect();
    on.sort_by(|x, y| x.0.total_cmp(&y.0));
    on.dedup_by_key(|x| x.1);
    on.into_iter().map(|(_, v)| v).collect()
}

/// No spikes: an edge run out and straight back bounds nothing.
fn without_spikes(mut out: Vec<usize>) -> Vec<usize> {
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
}
