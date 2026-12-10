//! Tidying lines: needless points dropped, open lines joined where their ends touch.

use super::{dist2_seg, Path, P, SAME};
use std::collections::HashMap;

/// Removes points that lie within `tol` of the straight line between their neighbours.
pub(crate) fn simplify_loop(pts: &[P], tol: f64) -> Vec<P> {
    let tol2 = tol * tol;
    let mut out: Vec<P> = Vec::with_capacity(pts.len());
    for (i, p) in pts.iter().enumerate() {
        let next = pts[(i + 1) % pts.len()];
        if let Some(prev) = out.last() {
            if dist2_seg(*p, *prev, next) < tol2 {
                continue;
            }
        }
        out.push(*p);
    }
    if out.len() >= 3 {
        out
    } else {
        pts.to_vec()
    }
}

/// Connects open lines whose ends touch within `tolerance`. The closest pairs of ends over the whole
/// drawing are joined first (so an end goes to its nearest neighbour, not merely the first found),
/// a chain whose ends meet is closed, and two ends a little apart meet halfway, leaving no tiny
/// step at the joint.
pub fn join_paths(paths: Vec<Path>, tolerance: f64) -> Vec<Path> {
    let dist = |a: P, b: P| (a[0] - b[0]).hypot(a[1] - b[1]);
    let mid = |a: P, b: P| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    let mut keep = Vec::new();
    let mut open: Vec<Vec<P>> = Vec::new();
    for p in paths {
        if p.closed {
            keep.push(p);
        } else if p.pts.len() >= 2 {
            open.push(p.pts);
        }
    }
    let n = open.len();
    // End 2k is line k's start, 2k+1 its end.
    // Only lines of two points or more are in `open`.
    let end_point = |e: usize| if e.is_multiple_of(2) { open[e / 2][0] } else { *open[e / 2].last().unwrap() };
    // Nearby ends found through a grid of cells as big as the tolerance.
    let cell = tolerance.max(SAME);
    let key = |p: P| ((p[0] / cell).floor() as i64, (p[1] / cell).floor() as i64);
    let mut grid: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for e in 0..2 * n {
        grid.entry(key(end_point(e))).or_default().push(e);
    }
    let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
    for a in 0..2 * n {
        let (cx, cy) = key(end_point(a));
        for dx in -1..=1 {
            for dy in -1..=1 {
                for &b in grid.get(&(cx + dx, cy + dy)).map_or(&[][..], |v| &v[..]) {
                    // A line's own two ends close it only when it is more than one straight piece.
                    if b <= a || (a / 2 == b / 2 && open[a / 2].len() <= 2) {
                        continue;
                    }
                    let d = dist(end_point(a), end_point(b));
                    if d <= tolerance {
                        pairs.push((d, a, b));
                    }
                }
            }
        }
    }
    pairs.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut link: Vec<Option<usize>> = vec![None; 2 * n];
    for (_, a, b) in pairs {
        if link[a].is_none() && link[b].is_none() {
            link[a] = Some(b);
            link[b] = Some(a);
        }
    }
    let oriented = |k: usize, from_start: bool| -> Vec<P> {
        let mut pts = open[k].clone();
        if !from_start {
            pts.reverse();
        }
        pts
    };
    let mut used = vec![false; n];
    // Walks from end `e` of its line, along it and on through the joints. True when it came back
    // round to where it started (a closed chain).
    let walk = |e: usize, used: &mut Vec<bool>| -> (Vec<P>, bool) {
        let first = e / 2;
        let mut out: Vec<P> = Vec::new();
        let mut at = e;
        loop {
            let k = at / 2;
            used[k] = true;
            let seq = oriented(k, at.is_multiple_of(2));
            match out.last_mut() {
                Some(last) => {
                    *last = mid(*last, seq[0]);
                    out.extend(seq.into_iter().skip(1));
                }
                None => out = seq,
            }
            let other = k * 2 + 1 - at % 2;
            match link[other] {
                Some(next) if next / 2 == first && next == e => {
                    // Back where it began: the last joint closes the shape.
                    // `out` holds at least this line's points by now.
                    let last = out.pop().unwrap();
                    out[0] = mid(last, out[0]);
                    return (out, true);
                }
                Some(next) if !used[next / 2] => at = next,
                _ => return (out, false),
            }
        }
    };
    // Chains with a loose end first, then what's left goes round in loops.
    for e in 0..2 * n {
        if link[e].is_none() && !used[e / 2] {
            let (pts, closed) = walk(e, &mut used);
            keep.push(if closed { Path::closed(pts) } else { Path::open(pts) });
        }
    }
    for k in 0..n {
        if !used[k] {
            let (pts, closed) = walk(2 * k, &mut used);
            keep.push(if closed && pts.len() >= 3 { Path::closed(pts) } else { Path::open(pts) });
        }
    }
    keep
}
