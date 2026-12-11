//! A text block's letters laid along its base line, line under line.

use super::bytes::f64_at;
use crate::geometry::geom::{Path, P};

/// How far apart lines of text are, in font sizes (estimated: on an 18-line text job of the person's the
/// last line then sits on the text box's bottom margin to within 0.3 of 320).
const LINE_PITCH: f64 = 1.5;

/// A block's letters being laid along its base line, line under line. Lines go down from the
/// base line, which is the first one's, `LINE_PITCH` times the font size apart (estimated: on an
/// 18-line text job of the person's that puts the last line on the box's bottom margin to within
/// 0.05 of 320).
pub(super) struct TextLayout<'a> {
    base: &'a Path,
    /// The 2 × 3 matrix the whole block goes through.
    m: &'a [f64],
    justify: u32,
    base_len: f64,
    /// The line being laid, how far down it is, and the font size last read.
    pub(super) line: usize,
    drop: f64,
    size: f64,
    /// The pen along the line, and whether no letter of the line has been put yet.
    pub(super) s: f64,
    fresh_line: bool,
    /// The letters of the line being laid: where each middle stands, its outlines and how far
    /// down; and how far the line reaches.
    placed: Vec<(f64, Vec<Path>, f64)>,
    reach: f64,
    pub(super) paths: Vec<Path>,
}

impl<'a> TextLayout<'a> {
    pub(super) fn new(base: &'a Path, m: &'a [f64], justify: u32) -> TextLayout<'a> {
        let base_len: f64 = base.pts.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum();
        TextLayout {
            base,
            m,
            justify,
            base_len,
            line: 0,
            drop: 0.0,
            size: 0.0,
            s: 0.0,
            fresh_line: true,
            placed: Vec::new(),
            reach: 0.0,
            paths: Vec::new(),
        }
    }

    /// The place at the distance `s` along the base line, and the way it runs there.
    fn along(&self, s: f64) -> (P, P) {
        let base = self.base;
        let mut left = s;
        for w in base.pts.windows(2) {
            let (dx, dy) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
            let len = dx.hypot(dy);
            if len > crate::geometry::geom::NIL && (left <= len || std::ptr::eq(w.as_ptr(), base.pts[base.pts.len() - 2..].as_ptr())) {
                let u = [dx / len, dy / len];
                return ([w[0][0] + u[0] * left, w[0][1] + u[1] * left], u);
            }
            left -= len;
        }
        (base.pts[0], [1.0, 0.0])
    }

    /// The line being laid is done: its letters go where the block's alignment puts them.
    pub(super) fn end_line(&mut self) {
        let offset = match self.justify {
            1 => self.base_len - self.reach,
            2 => (self.base_len - self.reach) / 2.0,
            _ => 0.0,
        };
        let m = self.m;
        for (centre, outlines, drop) in std::mem::take(&mut self.placed) {
            let (at, u) = self.along(centre + offset);
            for mut path in outlines {
                for pt in &mut path.pts {
                    let py = pt[1] - drop;
                    let (x, y) = (at[0] + u[0] * pt[0] - u[1] * py, at[1] + u[1] * pt[0] + u[0] * py);
                    *pt = [m[0] * x + m[1] * y + m[2], m[3] * x + m[4] * y + m[5]];
                }
                self.paths.push(path);
            }
        }
        self.reach = 0.0;
    }

    /// The letters go on with the line numbered `in_line`, the pen back at its start.
    pub(super) fn new_line(&mut self, in_line: usize) {
        self.end_line();
        self.drop += (in_line - self.line) as f64 * LINE_PITCH * self.size;
        self.line = in_line;
        self.s = 0.0;
        self.fresh_line = true;
    }

    /// A letter put at the pen: its outlines, the last of which ends at `e`, where the letter's
    /// sizes are written.
    pub(super) fn put(&mut self, d: &[u8], outlines: Vec<Path>, e: usize) {
        let (lo, hi) = crate::geometry::geom::bbox(&outlines).unwrap_or(([0.0; 2], [0.0; 2]));
        let ok = f64_at(d, e + 87) == Some(1.0);
        if ok {
            self.size = f64_at(d, e + 55).filter(|v| v.is_finite() && *v > 0.0).unwrap_or(self.size);
        }
        let width = if ok { f64_at(d, e + 79).unwrap_or(hi[0] - lo[0]) } else { hi[0] - lo[0] };
        // The letter's middle stands past the pen; the line starts at the first letter's left edge.
        let middle = if ok { f64_at(d, e + 39).filter(|v| v.is_finite()).unwrap_or(width / 2.0) } else { width / 2.0 };
        if self.fresh_line {
            self.s -= middle - width / 2.0;
            self.fresh_line = false;
        }
        self.reach = self.reach.max(self.s + middle + width / 2.0);
        self.placed.push((self.s + middle, outlines, self.drop));
    }
}
