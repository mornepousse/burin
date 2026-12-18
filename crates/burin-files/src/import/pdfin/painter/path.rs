//! The path in hand: its lines, curves, rectangles and arcs, made into points as they come, and
//! painted or dropped.

use super::Painter;
use crate::import::LeftOut;
use burin_geometry::geom::{Path, P};

impl Painter {
    pub(super) fn end_subpath(&mut self, closed: bool) {
        if self.pen.current.len() >= 2 {
            let mut pts = std::mem::take(&mut self.pen.current);
            let ends_at_start =
                pts.len() > 2 && (pts[0][0] - pts[pts.len() - 1][0]).hypot(pts[0][1] - pts[pts.len() - 1][1]) < burin_geometry::geom::SAME;
            if ends_at_start {
                pts.pop();
            }
            self.pen.path.push(if closed || ends_at_start { Path::closed(pts) } else { Path::open(pts) });
        }
        self.pen.current.clear();
    }

    pub(super) fn line_to(&mut self, q: P) {
        let from = std::mem::replace(&mut self.pen.at, q);
        let first = usize::from(self.pen.current.is_empty());
        if !self.room(1 + first) {
            return;
        }
        if first == 1 {
            self.pen.current.push(self.place(from[0], from[1]));
        }
        self.pen.current.push(self.place(q[0], q[1]));
    }

    pub(super) fn curve_to(&mut self, c1: P, c2: P, end: P) {
        let (a, b, c, d) =
            (self.place(self.pen.at[0], self.pen.at[1]), self.place(c1[0], c1[1]), self.place(c2[0], c2[1]), self.place(end[0], end[1]));
        let n = burin_geometry::bezier::steps_within(a, b, c, d, self.sag).clamp(2, 400);
        let first = usize::from(self.pen.current.is_empty());
        if !self.room(n + first) {
            self.pen.at = end;
            return;
        }
        if first == 1 {
            self.pen.current.push(a);
        }
        for k in 1..=n {
            let t = k as f64 / n as f64;
            let u = 1.0 - t;
            let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
            self.pen
                .current
                .push([w[0] * a[0] + w[1] * b[0] + w[2] * c[0] + w[3] * d[0], w[0] * a[1] + w[1] * b[1] + w[2] * c[1] + w[3] * d[1]]);
        }
        self.pen.at = end;
    }

    /// The path painted, or dropped.
    pub(super) fn paint(&mut self, filled: bool, keep: bool) {
        self.end_subpath(filled);
        let pen = std::mem::take(&mut self.pen);
        if keep && pen.cut {
            return self.left_out.add(LeftOut::TooBig);
        }
        let path = pen.path;
        if !keep || path.is_empty() {
            return;
        }
        if self.marked.contains(&true) {
            self.left_out.add(LeftOut::Hidden);
        } else {
            self.objects.push(path);
        }
    }

    /// The pen put somewhere without drawing.
    pub(super) fn move_to(&mut self, p: P) {
        self.end_subpath(false);
        self.pen.at = p;
        self.pen.start = p;
        self.pen.placed = true;
    }

    /// A rectangle, whole, from its corner.
    pub(super) fn rectangle(&mut self, x: f64, y: f64, w: f64, h: f64) {
        self.end_subpath(false);
        if !self.room(4) {
            return;
        }
        self.pen.current = vec![self.place(x, y), self.place(x + w, y), self.place(x + w, y + h), self.place(x, y + h)];
        self.end_subpath(true);
        self.pen.at = [x, y];
        self.pen.start = self.pen.at;
        self.pen.placed = true;
    }

    /// An arc round `c` between two angles in degrees, joined by a line to where the pen is.
    pub(super) fn arc(&mut self, c: P, r: f64, from: f64, to: f64, clockwise: bool) {
        // Round the right way: as many turns on as it takes.
        let turn = if clockwise { (from - to).rem_euclid(360.0) } else { (to - from).rem_euclid(360.0) };
        let turn = if turn == 0.0 && from != to { 360.0 } else { turn };
        let sweep = if clockwise { -turn } else { turn }.to_radians();
        let at = |t: f64| [c[0] + r * t.cos(), c[1] + r * t.sin()];
        let start = from.to_radians();
        let size = (self.ctm[0] * self.ctm[3] - self.ctm[1] * self.ctm[2]).abs().sqrt() * r.abs();
        let steps = ((sweep.abs() * (size / (8.0 * self.sag)).sqrt()).ceil() as usize).clamp(8, 4096);
        // Not worked out at all when its points can't all be kept.
        if self.budget.points_left() < steps + 2 {
            self.room(steps + 2);
            self.pen.at = at(start + sweep);
            return;
        }
        if self.pen.placed {
            self.line_to(at(start));
        } else {
            self.move_to(at(start));
        }
        for k in 1..=steps {
            self.line_to(at(start + sweep * k as f64 / steps as f64));
        }
    }
}
