//! Tidying lines: needless points dropped, open lines joined where their ends touch.

use super::{dist2_seg, Path, P, SAME};
use std::collections::HashMap;

/// Removes points that lie within `tol` of the straight line between their neighbours.
pub fn simplify_loop(pts: &[P], tol: f64) -> Vec<P> {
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
    joined_from(paths, tolerance).into_iter().map(|j| j.0).collect()
}

/// The same, each line with which of `paths` it is made of.
pub fn joined_from(paths: Vec<Path>, tolerance: f64) -> Vec<(Path, Vec<usize>)> {
    let mut keep = Vec::new();
    let mut open: Vec<Vec<P>> = Vec::new();
    let mut place = Vec::new();
    for (i, p) in paths.into_iter().enumerate() {
        if p.closed {
            keep.push((p, vec![i]));
        } else if p.pts.len() >= 2 {
            open.push(p.pts);
            place.push(i);
        }
    }
    let n = open.len();
    let link = linked_ends(&open, tolerance);
    let mut used = vec![false; n];
    // Chains with a loose end first, then what's left goes round in loops.
    for e in 0..2 * n {
        if link[e].is_none() && !used[e / 2] {
            let (pts, closed, from) = walk_chain(&open, &link, e, &mut used);
            keep.push((if closed { Path::closed(pts) } else { Path::open(pts) }, from.into_iter().map(|k| place[k]).collect()));
        }
    }
    for k in 0..n {
        if !used[k] {
            let (pts, closed, from) = walk_chain(&open, &link, 2 * k, &mut used);
            let path = if closed && pts.len() >= 3 { Path::closed(pts) } else { Path::open(pts) };
            keep.push((path, from.into_iter().map(|k| place[k]).collect()));
        }
    }
    keep
}

/// An end of an open line: end 2k is line k's start, 2k+1 its end.
fn end_point(open: &[Vec<P>], e: usize) -> P {
    // Only lines of two points or more are in `open`.
    let line = &open[e / 2];
    if e.is_multiple_of(2) {
        line[0]
    } else {
        line[line.len() - 1]
    }
}

/// Every two ends of the open lines no further apart than `tolerance`: how far apart, and which ends.
fn near_end_pairs(open: &[Vec<P>], tolerance: f64) -> Vec<(f64, usize, usize)> {
    let dist = |a: P, b: P| (a[0] - b[0]).hypot(a[1] - b[1]);
    let n = open.len();
    // Nearby ends found through a grid of cells as big as the tolerance.
    let cell = tolerance.max(SAME);
    let key = |p: P| ((p[0] / cell).floor() as i64, (p[1] / cell).floor() as i64);
    let mut grid: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for e in 0..2 * n {
        grid.entry(key(end_point(open, e))).or_default().push(e);
    }
    let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
    for a in 0..2 * n {
        let (cx, cy) = key(end_point(open, a));
        for dx in -1..=1 {
            for dy in -1..=1 {
                for &b in grid.get(&(cx + dx, cy + dy)).map_or(&[][..], |v| &v[..]) {
                    // A line's own two ends close it only when it is more than one straight piece.
                    if b <= a || (a / 2 == b / 2 && open[a / 2].len() <= 2) {
                        continue;
                    }
                    let d = dist(end_point(open, a), end_point(open, b));
                    if d <= tolerance {
                        pairs.push((d, a, b));
                    }
                }
            }
        }
    }
    pairs
}

/// For each end of the open lines, the end it is joined to: the closest pairs are taken first.
fn linked_ends(open: &[Vec<P>], tolerance: f64) -> Vec<Option<usize>> {
    let mut pairs = near_end_pairs(open, tolerance);
    pairs.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut link: Vec<Option<usize>> = vec![None; 2 * open.len()];
    for (_, a, b) in pairs {
        if link[a].is_none() && link[b].is_none() {
            link[a] = Some(b);
            link[b] = Some(a);
        }
    }
    link
}

/// Walks from end `e` of its line, along it and on through the joints. True when it came back
/// round to where it started (a closed chain); then the lines walked along.
fn walk_chain(open: &[Vec<P>], link: &[Option<usize>], e: usize, used: &mut [bool]) -> (Vec<P>, bool, Vec<usize>) {
    let mid = |a: P, b: P| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    let oriented = |k: usize, from_start: bool| -> Vec<P> {
        let mut pts = open[k].clone();
        if !from_start {
            pts.reverse();
        }
        pts
    };
    let first = e / 2;
    let mut out: Vec<P> = Vec::new();
    let mut walked = Vec::new();
    let mut at = e;
    loop {
        let k = at / 2;
        used[k] = true;
        walked.push(k);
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
                if let Some(last) = out.pop() {
                    out[0] = mid(last, out[0]);
                }
                return (out, true, walked);
            }
            Some(next) if !used[next / 2] => at = next,
            _ => return (out, false, walked),
        }
    }
}
