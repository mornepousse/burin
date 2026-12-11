//! A stretch of a shape between two nodes, pulled sideways with the pointer.

use crate::project::Prim;
use crate::ui::app::*;

/// How near the pointer must be to a stretch of line to take hold of it, in pixels on screen.
const STRETCH_REACH: f32 = 7.0;

/// A stretch of a shape's line between two of its points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stretch {
    pub id: u64,
    path: usize,
    /// Which stretch: the point it starts from.
    piece: usize,
    /// How far along it, 0 to 1.
    t: f64,
}

impl App {
    /// The stretch of line of a chosen shape under `p`, to drag whole.
    pub(in crate::ui::drawing) fn stretch_under(&self, p: egui::Pos2) -> Option<Stretch> {
        let at = self.drawing.view2d.to_world(p);
        let reach = (STRETCH_REACH / self.drawing.view2d.scale) as f64;
        let mut best: Option<(f64, Stretch)> = None;
        let mut offer = |d: f64, s: Stretch| {
            if d <= reach && best.as_ref().is_none_or(|b| d < b.0) {
                best = Some((d, s));
            }
        };
        for v in self.work.chosen_vectors() {
            if let Prim::Bezier { anchors, closed } = &v.prim {
                if let Some((piece, t, _, d)) = crate::bezier::nearest(anchors, *closed, at) {
                    offer(d, Stretch { id: v.id, path: 0, piece, t });
                }
                continue;
            }
            for (path, line) in v.paths.iter().enumerate() {
                let n = line.pts.len();
                for piece in 0..n {
                    let d = crate::geom::dist2_seg(at, line.pts[piece], line.pts[(piece + 1) % n]).sqrt();
                    if d <= reach && is_straight_stretch(line, piece) {
                        offer(d, Stretch { id: v.id, path, piece, t: 0.5 });
                    }
                }
            }
        }
        best.map(|b| b.1)
    }

    /// Puts shape `s` drags a stretch of back to `from`, then moves that stretch by `d` (or, with
    /// `bend`, pulls a curve's stretch into a bend).
    pub(in crate::ui::drawing) fn drag_stretch(
        &mut self,
        s: Stretch,
        from: &(Prim, Vec<crate::geom::Path>),
        d: crate::geom::P,
        bend: bool,
    ) {
        let Some(v) = self.work.doc.vectors.iter_mut().find(|v| v.id == s.id) else { return };
        (v.prim, v.paths) = from.clone();
        if d == [0.0, 0.0] {
            return;
        }
        if let Prim::Bezier { anchors, closed } = &mut v.prim {
            if bend {
                crate::bezier::bend_piece(anchors, *closed, s.piece, s.t, d);
            } else {
                crate::bezier::shift_piece(anchors, *closed, s.piece, d);
            }
            v.paths = v.prim.paths();
        } else if let Some(line) = v.paths.get_mut(s.path) {
            let n = line.pts.len();
            for k in [s.piece, (s.piece + 1) % n] {
                let q = &mut line.pts[k];
                *q = [q[0] + d[0], q[1] + d[1]];
            }
            v.prim = Prim::Free;
        }
    }
}

/// Whether stretch `i` of a line drawn as points is a real side: not one of the many short ones
/// that draw a round.
fn is_straight_stretch(line: &crate::geom::Path, i: usize) -> bool {
    let n = line.pts.len();
    if n < 2 || (!line.closed && i + 1 >= n) {
        return false;
    }
    let at = |k: usize| line.pts[k % n];
    let (a, b) = (at(i), at(i + 1));
    let turns = |p: crate::geom::P, q: crate::geom::P, r: crate::geom::P| {
        let (u, w) = ([q[0] - p[0], q[1] - p[1]], [r[0] - q[0], r[1] - q[1]]);
        (u[0] * w[1] - u[1] * w[0]).atan2(u[0] * w[0] + u[1] * w[1]).abs() > 12f64.to_radians()
    };
    let first = (!line.closed && i == 0) || turns(at(i + n - 1), a, b);
    let last = (!line.closed && i + 2 == n) || turns(a, b, at(i + 2));
    first && last
}
