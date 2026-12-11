//! MaxiCode's hexagons and rings.

use super::cells::Cells;
use super::CodeShapes;
use crate::geometry::geom::{circle, Path, P};
use std::collections::HashMap;

/// The neck between two hexagons that touch: one side of a hexagon 1 wide.
pub(super) const NARROWEST: f64 = 1.0 / SQRT_3;
const SQRT_3: f64 = 1.732_050_807_568_877_2;
/// The edges of the three rings, from the outside in, for hexagons 1 wide: the largest is 9 wide,
/// the hole in the middle as wide as a hexagon from point to point, and the five steps between
/// the same (ISO/IEC 16023, 4.11.4).
const RINGS: usize = 6;
const LARGEST_RING: f64 = 4.5;
const SMALLEST_RING: f64 = 1.0 / SQRT_3;
/// Where a hexagon's points are from its middle, anticlockwise: across in half hexagons, up in
/// quarters of the distance between its top and bottom points.
const POINTS: [[i32; 2]; 6] = [[1, -1], [1, 1], [0, 2], [-1, 1], [-1, -1], [0, -2]];

/// The dark hexagons, with those that touch in one outline, and the rings.
pub(super) fn shapes(cells: &Cells, module: f64, margins: [usize; 4], inverted: bool) -> CodeShapes {
    let [left, right, below, above] = margins.map(|m| m as f64);
    // Half a hexagon, and a quarter of its height from point to point.
    let (across, up) = (module / 2.0, module / (2.0 * SQRT_3));
    let place = |[x, y]: [i32; 2]| [left * module + f64::from(x) * across, below * module + f64::from(y) * up];
    let rows = cells.rows() as i32;
    let mut paths: Vec<Path> = loops(cells).into_iter().map(|points| Path::closed(points.into_iter().map(place).collect())).collect();
    let middle = place([cells.columns() as i32 - 1, (3 * (rows - 1) + 4) / 2]);
    paths.extend(rings(middle, module));
    let shapes = CodeShapes {
        paths,
        width: (cells.columns() as f64 + left + right) * module,
        height: f64::from(3 * (rows - 1) + 4) * up + (below + above) * module,
        module,
        narrowest: module,
    };
    if inverted {
        shapes.inverted()
    } else {
        shapes
    }
}

/// The three rings: the outside of each anticlockwise, the inside clockwise.
fn rings(middle: P, module: f64) -> impl Iterator<Item = Path> {
    (0..RINGS).map(move |k| {
        let radius = LARGEST_RING - (LARGEST_RING - SMALLEST_RING) * k as f64 / (RINGS - 1) as f64;
        let mut points = circle(middle, radius * module);
        if k % 2 == 1 {
            points.reverse();
        }
        Path::closed(points)
    })
}

/// The outlines of the dark hexagons: the sides that two of them share are left out. No more than
/// three hexagons meet at a point, so each point of an outline has one way on.
fn loops(cells: &Cells) -> Vec<Vec<[i32; 2]>> {
    let mut sides: HashMap<[i32; 2], [i32; 2]> = HashMap::new();
    let rows = cells.rows();
    let mut starts = Vec::new();
    for row in 0..rows {
        for column in (0..cells.columns()).filter(|c| cells.is_dark(*c, row)) {
            let middle = [2 * column as i32 + 1 + (row % 2) as i32, 3 * (rows - 1 - row) as i32 + 2];
            let point = |k: usize| [0, 1].map(|i| middle[i] + POINTS[k % 6][i]);
            for k in 0..6 {
                let (from, to) = (point(k), point(k + 1));
                if sides.get(&to) == Some(&from) {
                    sides.remove(&to);
                } else {
                    sides.insert(from, to);
                }
                starts.push(from);
            }
        }
    }
    let mut out = Vec::new();
    for start in starts {
        let mut points = Vec::new();
        let mut at = start;
        while let Some(next) = sides.remove(&at) {
            points.push(at);
            at = next;
        }
        if !points.is_empty() {
            out.push(points);
        }
    }
    out
}
