//! What a dimension measures: the two points and where its line sits.

use super::Mark;
use crate::geom::{self, Path, P};

/// How long an arrow head is, for text of height 1.
const ARROW_HEAD: f64 = 0.6;

/// Where a dimension is: between two points, its line parallel to `dir` and `off` from the first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui::drawing) struct Span {
    pub a: P,
    pub b: P,
    /// Of length 1, the way from `a` to `b` is measured.
    pub dir: P,
    pub off: f64,
    /// The height of its text.
    pub size: f64,
}

impl Span {
    /// What it measures.
    pub(super) fn length(&self) -> f64 {
        dot([self.b[0] - self.a[0], self.b[1] - self.a[1]], self.dir)
    }

    /// The two ends of its line.
    pub(super) fn line(&self) -> (P, P) {
        let (n, len) = (left_of(self.dir), self.length());
        let p = [self.a[0] + n[0] * self.off, self.a[1] + n[1] * self.off];
        (p, [p[0] + self.dir[0] * len, p[1] + self.dir[1] * len])
    }

    /// The way its text is read, never upside down.
    pub(super) fn reading(&self) -> P {
        if self.dir[0] < -1e-9 || (self.dir[0].abs() <= geom::SAME && self.dir[1] < 0.0) {
            [-self.dir[0], -self.dir[1]]
        } else {
            self.dir
        }
    }

    /// Its lines: one from each end, the line between with an arrow at each end, then its text.
    pub(in crate::ui::drawing) fn paths(&self, mark: &Mark) -> Vec<Path> {
        let (p, q) = self.line();
        let head = self.size * ARROW_HEAD;
        let arrow = |at: P, d: P| {
            let n = left_of(d);
            let wing = |s: f64| [at[0] + (d[0] + n[0] * 0.35 * s) * head, at[1] + (d[1] + n[1] * 0.35 * s) * head];
            vec![wing(1.0), at, wing(-1.0)]
        };
        let mut paths = vec![
            Path::open(vec![self.a, p]),
            Path::open(vec![self.b, q]),
            Path::open(vec![p, q]),
            Path::open(arrow(p, self.dir)),
            Path::open(arrow(q, [-self.dir[0], -self.dir[1]])),
        ];
        let label = if mark.text.is_empty() { format!("{:.*}", mark.decimals, self.length()) } else { mark.text.clone() };
        let read = self.reading();
        let up = left_of(read);
        let (along, above) = (mark.place[0] * self.size, (mark.place[1] + 0.4) * self.size);
        let at = [(p[0] + q[0]) / 2.0 + read[0] * along + up[0] * above, (p[1] + q[1]) / 2.0 + read[1] * along + up[1] * above];
        let glyphs = crate::fonts::text_paths(&label, self.size, [0.0, 0.0], &crate::fonts::TextStyle::default());
        let width = geom::bbox(&glyphs).map_or(0.0, |(_, hi)| hi[0]);
        for mut g in glyphs {
            for t in &mut g.pts {
                let x = t[0] - width / 2.0;
                *t = [at[0] + x * read[0] + t[1] * up[0], at[1] + x * read[1] + t[1] * up[1]];
            }
            paths.push(g);
        }
        paths
    }

    /// The span a dimension's lines show, wherever they were moved, turned or resized to since.
    /// None once they're no longer laid out as a dimension's.
    pub(super) fn of(paths: &[Path]) -> Option<Span> {
        let [a, b, line, head, tail, ..] = paths else { return None };
        let (&[a, p], &[b, q], &[p2, q2]) = (a.pts.as_slice(), b.pts.as_slice(), line.pts.as_slice()) else { return None };
        let close = |x: P, y: P| (x[0] - y[0]).hypot(x[1] - y[1]) < geom::NEAR;
        if !close(p, p2) || !close(q, q2) || head.pts.len() != 3 || tail.pts.len() != 3 || !close(head.pts[1], p) {
            return None;
        }
        let len = (q[0] - p[0]).hypot(q[1] - p[1]);
        if len < geom::NEAR {
            return None;
        }
        let dir = [(q[0] - p[0]) / len, (q[1] - p[1]) / len];
        let off = dot([p[0] - a[0], p[1] - a[1]], left_of(dir));
        let size = dot([head.pts[0][0] - p[0], head.pts[0][1] - p[1]], dir).abs() / ARROW_HEAD;
        // Stretched out of square, its ends are no longer straight across from its line.
        let span = Span { a, b, dir, off, size };
        let (x, y) = span.line();
        (close(x, p) && close(y, q) && size > geom::SAME).then_some(span)
    }

    /// The same with its ends at `a` and `b`, its line where it was. None when they're too close.
    pub(super) fn between(&self, a: P, b: P, mark: &Mark) -> Option<Span> {
        let d = [b[0] - a[0], b[1] - a[1]];
        let len = if mark.along { d[0].hypot(d[1]) } else { dot(d, self.dir).abs() };
        if len < geom::NEAR {
            return None;
        }
        let mut new = Span { a, b, ..*self };
        if mark.along {
            new.dir = [d[0] / len, d[1] / len];
        } else {
            // Its line stays where it is; crossing over the other end turns it round.
            let (p, _) = self.line();
            new.off = dot([p[0] - a[0], p[1] - a[1]], left_of(self.dir));
            if dot(d, self.dir) < 0.0 {
                new.dir = [-self.dir[0], -self.dir[1]];
                new.off = -new.off;
            }
        }
        Some(new)
    }
}

pub(super) fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

pub(super) fn left_of(d: P) -> P {
    [-d[1], d[0]]
}
