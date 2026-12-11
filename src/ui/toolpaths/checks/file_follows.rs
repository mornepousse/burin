//! The machine file read back and compared with the toolpath it was written from.

use super::Finding;
use super::Level;
use crate::cam::toolpath::{self};
use crate::project::{Toolpath, Units};
use crate::ui::app::*;
use std::collections::HashMap;

/// How far the machine file may stray from the toolpath it was written from, in millimetres: its
/// arcs follow the curves the toolpath draws as small sides, so a little more than the arc tolerance.
/// LinuxCNC refuses arcs whose ends don't agree.
const FILE_STRAY_MM: f64 = 0.2;

/// Reads the toolpath's machine file back as the machine would, and checks that it goes where the
/// toolpath does and cuts all of it. Says nothing for a file Burin can't read back.
pub(super) fn file_follows(app: &App, tp: &Toolpath) -> Option<Finding> {
    if app.resume.from.is_some() {
        return None;
    }
    let text = app.gcode_from(&[tp], &tp.op.name)?;
    let read = crate::cam::gcodein::read(&text);
    if !read.moves.iter().any(|m| !m.rapid) {
        return None;
    }
    let (origin, z_shift, k) = app.output_space();
    let expected: Vec<toolpath::Move> = tp
        .moves
        .iter()
        .map(|m| toolpath::Move { p: [(m.p[0] - origin[0]) * k, (m.p[1] - origin[1]) * k, (m.p[2] + z_shift) * k], ..*m })
        .collect();
    let mm = if app.doc.job.units == Units::Mm { 1.0 } else { 1.0 / 25.4 };
    let limit = FILE_STRAY_MM * mm * k;
    let cuts = |moves: &[toolpath::Move]| moves.iter().filter(|m| !m.rapid).map(|m| m.p).collect::<Vec<_>>();
    // Where the file cuts that the toolpath doesn't go, then what the toolpath cuts that the file misses.
    let (wrong, first) = strays(&cuts(&read.moves), &expected, limit);
    let (missed, missed_at) = strays(&cuts(&expected), &read.moves, limit);
    if wrong + missed == 0 {
        return None;
    }
    let at = first.or(missed_at).unwrap_or_default();
    let unit = if k * mm > 0.5 { "mm" } else { "in" };
    Some(Finding {
        level: Level::Danger,
        toolpath: tp.op.name.clone(),
        text: tn!(
            wrong + missed,
            "Read back, its machine file strays more than {} {unit} from the toolpath at {} point, near X{} Y{} Z{}: the machine wouldn't cut what the toolpath shows. Don't run it; save it with another machine, or without arcs.",
            "Read back, its machine file strays more than {} {unit} from the toolpath at {} points, the first near X{} Y{} Z{}: the machine wouldn't cut what the toolpath shows. Don't run it; save it with another machine, or without arcs.",
            toolpath::trim(limit),
            wrong + missed,
            toolpath::trim(at[0]),
            toolpath::trim(at[1]),
            toolpath::trim(at[2])
        ),
    })
}

/// How many of the points are further than `limit` from every move of `path`, and the first of them.
pub(super) fn strays(points: &[[f64; 3]], path: &[toolpath::Move], limit: f64) -> (usize, Option<[f64; 3]>) {
    let cell = (limit * 4.0).max(crate::geom::SAME);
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
