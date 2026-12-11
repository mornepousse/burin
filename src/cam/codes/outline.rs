//! The outlines of the dark squares.

use super::cells::Cells;
use crate::geometry::geom::{Path, P};
use std::collections::HashSet;

/// Where two dark squares touch by a corner only, both corners are cut off by this share of a
/// square: they come out as two shapes that don't touch, rather than as lines that meet in a point.
const CORNER_OFF: f64 = 0.02;
/// The four ways along the edges of the squares: right, up, left, down.
const WAYS: [[i32; 2]; 4] = [[1, 0], [0, 1], [-1, 0], [0, -1]];

/// One edge between a dark square and a light one: from which corner, and which way. The dark is
/// on its left.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Edge {
    from: [i32; 2],
    way: usize,
}

/// Outlines of the dark parts, anticlockwise, and of the holes in them, clockwise. `xs` is where
/// each column starts and the last one ends, `ys` the same for the rows from the bottom up.
pub(super) fn outlines(cells: &Cells, xs: &[f64], ys: &[f64], module: f64) -> Vec<Path> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for y in 0..=cells.rows() as i32 {
        for x in 0..=cells.columns() as i32 {
            for way in 0..4 {
                let edge = Edge { from: [x, y], way };
                if is_edge(cells, edge) && !seen.contains(&edge) {
                    out.push(Path::closed(outline_from(cells, edge, xs, ys, module, &mut seen)));
                }
            }
        }
    }
    out
}

/// The outline that goes through this edge: its corners only.
fn outline_from(cells: &Cells, start: Edge, xs: &[f64], ys: &[f64], module: f64, seen: &mut HashSet<Edge>) -> Vec<P> {
    let mut pts = Vec::new();
    let mut edge = start;
    loop {
        seen.insert(edge);
        let [dx, dy] = WAYS[edge.way];
        let at = [edge.from[0] + dx, edge.from[1] + dy];
        let turned = |by: usize| Edge { from: at, way: (edge.way + by) % 4 };
        // The left first: round the same dark square, away from one that touches it by this corner.
        let (left, right) = (turned(1), turned(3));
        let next = [left, turned(0), right].into_iter().find(|e| is_edge(cells, *e)).unwrap_or(start);
        let p = [xs[at[0] as usize], ys[at[1] as usize]];
        if next == left && is_edge(cells, right) {
            let off = CORNER_OFF * module;
            let [nx, ny] = WAYS[next.way];
            pts.push([p[0] - dx as f64 * off, p[1] - dy as f64 * off]);
            pts.push([p[0] + nx as f64 * off, p[1] + ny as f64 * off]);
        } else if next.way != edge.way {
            pts.push(p);
        }
        edge = next;
        if edge == start {
            return pts;
        }
    }
}

/// Whether the dark is on the left of this edge and the light on its right.
fn is_edge(cells: &Cells, edge: Edge) -> bool {
    let [x, y] = edge.from;
    let (left, right) = match edge.way {
        0 => ([x, y], [x, y - 1]),
        1 => ([x - 1, y], [x, y]),
        2 => ([x - 1, y - 1], [x - 1, y]),
        _ => ([x, y - 1], [x - 1, y - 1]),
    };
    dark(cells, left) && !dark(cells, right)
}

/// Whether the square `x`, `y` is dark, counted from the bottom left; there is none outside.
fn dark(cells: &Cells, [x, y]: [i32; 2]) -> bool {
    let (columns, rows) = (cells.columns() as i32, cells.rows() as i32);
    (0..columns).contains(&x) && (0..rows).contains(&y) && cells.is_dark(x as usize, (rows - 1 - y) as usize)
}
