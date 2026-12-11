//! Comparing what a machine file does with the toolpath it was written from.

use crate::cam::toolpath;
use std::collections::HashMap;

/// How many of the points are further than `limit` from every move of `path`, and the first of them.
pub fn strays(points: &[[f64; 3]], path: &[toolpath::Move], limit: f64) -> (usize, Option<[f64; 3]>) {
    let cell = (limit * 4.0).max(crate::geometry::geom::SAME);
    let key = |x: f64, y: f64| ((x / cell).floor() as i64, (y / cell).floor() as i64);
    // Each move, under every cell it passes over.
    let mut grid: HashMap<(i64, i64), Vec<u32>> = HashMap::new();
    for i in 1..path.len() {
        let (a, b) = (path[i - 1].p, path[i].p);
        let steps = (((b[0] - a[0]).hypot(b[1] - a[1]) / (cell / 2.0)).ceil() as usize).max(1);
        let mut last = None;
        for s in 0..=steps {
            let t = s as f64 / steps as f64;
            let c = key(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t);
            if last != Some(c) {
                let list = grid.entry(c).or_default();
                if list.last() != Some(&(i as u32)) {
                    list.push(i as u32);
                }
                last = Some(c);
            }
        }
    }
    let near = |p: [f64; 3], i: usize| {
        let (a, b) = (path[i - 1].p, path[i].p);
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let len2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
        let t =
            if len2 < 1e-24 { 0.0 } else { (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1] + (p[2] - a[2]) * d[2]) / len2).clamp(0.0, 1.0) };
        let q = [a[0] + d[0] * t - p[0], a[1] + d[1] * t - p[1], a[2] + d[2] * t - p[2]];
        q[0] * q[0] + q[1] * q[1] + q[2] * q[2] <= limit * limit
    };
    let mut count = 0;
    let mut first = None;
    for p in points {
        let (cx, cy) = key(p[0], p[1]);
        let fine =
            (-1..=1).any(|dx| (-1..=1).any(|dy| grid.get(&(cx + dx, cy + dy)).is_some_and(|l| l.iter().any(|i| near(*p, *i as usize)))));
        if !fine {
            count += 1;
            first.get_or_insert(*p);
        }
    }
    (count, first)
}
