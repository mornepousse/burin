//! A stretch of a line between two of its points, pulled as a whole.

use crate::shapes::Shapes;
use crate::{Prim, Vector};
use burin_geometry::bezier;
use burin_geometry::geom::{self, Path, P};

/// A stretch of a shape's line between two of its points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    pub id: u64,
    path: usize,
    /// Which stretch: the point it starts from.
    piece: usize,
    /// How far along it, 0 to 1.
    t: f64,
}

impl Stretch {
    /// The stretch of these shapes' lines nearest to `at`, no farther than `reach`.
    pub fn near<'a>(shapes: impl Iterator<Item = &'a Vector>, at: P, reach: f64) -> Option<Stretch> {
        let mut best: Option<(f64, Stretch)> = None;
        let mut offer = |d: f64, s: Stretch| {
            if d <= reach && best.as_ref().is_none_or(|b| d < b.0) {
                best = Some((d, s));
            }
        };
        for v in shapes {
            if let Prim::Bezier { anchors, closed } = v.prim() {
                if let Some((piece, t, _, d)) = bezier::nearest(anchors, *closed, at) {
                    offer(d, Stretch { id: v.id(), path: 0, piece, t });
                }
                continue;
            }
            for (path, line) in v.paths.iter().enumerate() {
                let n = line.pts.len();
                for piece in 0..n {
                    let d = geom::dist2_seg(at, line.pts[piece], line.pts[(piece + 1) % n]).sqrt();
                    if d <= reach && is_straight_stretch(line, piece) {
                        offer(d, Stretch { id: v.id(), path, piece, t: 0.5 });
                    }
                }
            }
        }
        best.map(|b| b.1)
    }

    /// Puts the shape back to `from`, then moves the stretch by `d` (or, with `bend`, pulls a
    /// curve's stretch into a bend).
    pub fn drag(self, shapes: &mut Shapes, from: &(Prim, Vec<Path>), d: P, bend: bool) {
        let Some(v) = shapes.iter_mut().find(|v| v.id() == self.id) else { return };
        let (prim, paths) = from.clone();
        v.set_prim(prim);
        v.paths = paths;
        if d == [0.0, 0.0] {
            return;
        }
        if let Some((anchors, closed)) = v.curve_mut() {
            if bend {
                bezier::bend_piece(anchors, *closed, self.piece, self.t, d);
            } else {
                bezier::shift_piece(anchors, *closed, self.piece, d);
            }
            v.paths = v.prim().paths();
        } else if let Some(line) = v.paths.get_mut(self.path) {
            let n = line.pts.len();
            for k in [self.piece, (self.piece + 1) % n] {
                let q = &mut line.pts[k];
                *q = [q[0] + d[0], q[1] + d[1]];
            }
            v.forget_drawn_as();
        }
    }
}

/// Whether stretch `i` of a line drawn as points is a real side: not one of the many short ones
/// that draw a round.
fn is_straight_stretch(line: &Path, i: usize) -> bool {
    let n = line.pts.len();
    if n < 2 || (!line.closed && i + 1 >= n) {
        return false;
    }
    let at = |k: usize| line.pts[k % n];
    let (a, b) = (at(i), at(i + 1));
    let turns = |p: P, q: P, r: P| {
        let (u, w) = ([q[0] - p[0], q[1] - p[1]], [r[0] - q[0], r[1] - q[1]]);
        (u[0] * w[1] - u[1] * w[0]).atan2(u[0] * w[0] + u[1] * w[1]).abs() > 12f64.to_radians()
    };
    let first = (!line.closed && i == 0) || turns(at(i + n - 1), a, b);
    let last = (!line.closed && i + 2 == n) || turns(a, b, at(i + 2));
    first && last
}
