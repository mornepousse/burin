//! Nesting: laying parts out on a sheet, or in an outline, with the least waste. The places are
//! worked out here, on plain boxes and outlines; the program moves the shapes to them.

use crate::geom::{self, Path, P};

/// Room for boxes on a sheet, seen from the corner nesting starts in: along the rows, then across
/// them.
pub struct Board {
    pub run: f64,
    pub depth: f64,
    pub taken: Vec<(P, P)>,
}

/// How a box on a sheet turns into one on its `Board`, and back.
#[derive(Clone, Copy)]
pub struct Corner {
    pub w: f64,
    pub h: f64,
    pub border: f64,
    pub right: bool,
    pub top: bool,
    pub along_x: bool,
}

impl Corner {
    /// The corner of a sheet `w` by `h` with a `border` kept free: a right one, a top one, and
    /// whether the rows run along X.
    pub fn new(w: f64, h: f64, border: f64, (right, top): (bool, bool), along_x: bool) -> Corner {
        Corner { w, h, border, right, top, along_x }
    }

    pub fn on_board(&self, lo: P, hi: P) -> (P, P) {
        let x = if self.right { [self.w - hi[0], self.w - lo[0]] } else { [lo[0], hi[0]] };
        let y = if self.top { [self.h - hi[1], self.h - lo[1]] } else { [lo[1], hi[1]] };
        let (u, v) = if self.along_x { (x, y) } else { (y, x) };
        ([u[0] - self.border, v[0] - self.border], [u[1] - self.border, v[1] - self.border])
    }

    /// The bottom left corner, on the sheet, of a box `size` wide and high at `at` on the board.
    pub fn on_sheet(&self, at: P, size: P) -> P {
        let (x, y) = if self.along_x { (at[0], at[1]) } else { (at[1], at[0]) };
        let (x, y) = (x + self.border, y + self.border);
        [if self.right { self.w - x - size[0] } else { x }, if self.top { self.h - y - size[1] } else { y }]
    }

    pub fn board(&self, taken: Vec<(P, P)>) -> Board {
        let (w, h) = (self.w - 2.0 * self.border, self.h - 2.0 * self.border);
        let (run, depth) = if self.along_x { (w, h) } else { (h, w) };
        Board { run, depth, taken }
    }

    /// The first free place on the board for a box `size` wide and high, `clear` away from the
    /// others: taken, and given as its bottom left corner on the sheet.
    pub fn take(&self, board: &mut Board, size: P, clear: f64) -> Option<P> {
        let (run, depth) = if self.along_x { (size[0], size[1]) } else { (size[1], size[0]) };
        let at = board.spot(run, depth, clear)?;
        board.taken.push((at, [at[0] + run, at[1] + depth]));
        Some(self.on_sheet(at, size))
    }
}

impl Board {
    pub fn spot(&self, run: f64, depth: f64, clear: f64) -> Option<P> {
        pub const HAIR: f64 = 1e-9;
        // A box sits on the edge, or just past another one.
        let mut rows: Vec<f64> = std::iter::once(0.0).chain(self.taken.iter().map(|t| t.1[1] + clear)).filter(|v| *v >= 0.0).collect();
        rows.sort_by(f64::total_cmp);
        rows.dedup();
        for v in rows {
            if v + depth > self.depth + HAIR {
                break;
            }
            let beside: Vec<&(P, P)> =
                self.taken.iter().filter(|(lo, hi)| lo[1] < v + depth + clear - HAIR && hi[1] + clear > v + HAIR).collect();
            let mut u = 0.0;
            while u + run <= self.run + HAIR {
                match beside.iter().find(|(lo, hi)| lo[0] < u + run + clear - HAIR && hi[0] + clear > u + HAIR) {
                    Some((_, hi)) => u = hi[0] + clear,
                    None => return Some([u, v]),
                }
            }
        }
        None
    }
}

/// How far a point is from a segment.
pub fn seg_dist(p: P, a: P, b: P) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l = dx * dx + dy * dy;
    let t = if l > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
}

/// Whether the cells `a` to `b` (past the last) of row `y` are all free.
pub fn cells_free(rows: &[Vec<u64>], y: usize, a: usize, b: usize) -> bool {
    let mut i = a;
    while i < b {
        let (w, bit) = (i / 64, i % 64);
        let n = (64 - bit).min(b - i);
        let mask = if n == 64 { u64::MAX } else { ((1u64 << n) - 1) << bit };
        if rows[y][w] & mask != 0 {
            return false;
        }
        i += n;
    }
    true
}

/// Takes the cells `a` to `b` (past the last) of row `y`.
pub fn fill_cells(rows: &mut [Vec<u64>], y: usize, a: usize, b: usize) {
    for i in a..b {
        rows[y][i / 64] |= 1 << (i % 64);
    }
}

/// A point of a part turned about `centre` by the angle whose sine and cosine are `(s, k)`, after
/// being mirrored across `centre` if `flip`.
pub fn turned(p: P, centre: P, flip: bool, (s, k): (f64, f64)) -> P {
    let x = if flip { centre[0] - (p[0] - centre[0]) } else { p[0] };
    let (dx, dy) = (x - centre[0], p[1] - centre[1]);
    [centre[0] + dx * k - dy * s, centre[1] + dx * s + dy * k]
}

/// The middle of cell (`ix`, `iy`) of a grid of cells `cell` wide that starts at `origin`.
pub fn cell_centre(origin: P, cell: f64, ix: usize, iy: usize) -> P {
    [origin[0] + (ix as f64 + 0.5) * cell, origin[1] + (iy as f64 + 0.5) * cell]
}

/// The step, between places tried in a box from `lo` to `hi`, at the nester's `resolution`:
/// coarser only for a very big box.
pub fn search_step(lo: P, hi: P, resolution: f64) -> f64 {
    let cells = ((hi[0] - lo[0]) / resolution) * ((hi[1] - lo[1]) / resolution);
    resolution * (cells / 40_000.0).sqrt().max(1.0)
}

/// The first place in a hole for a box `gw` wide and `gh` high, `clear` from the hole's side and
/// from the boxes already `taken` in it, as the box's bottom left corner.
pub fn hole_spot(hole: &Path, taken: &[(P, P)], (gw, gh): (f64, f64), clear: f64, resolution: f64) -> Option<P> {
    let (hl, hh) = geom::bbox(std::slice::from_ref(hole))?;
    let step = search_step(hl, hh, resolution);
    let mut y = hl[1] + clear;
    while y + gh + clear <= hh[1] + crate::geom::SAME {
        let mut x = hl[0] + clear;
        while x + gw + clear <= hh[0] + crate::geom::SAME {
            let (lo, hi) = ([x, y], [x + gw, y + gh]);
            let free =
                taken.iter().all(|(a, b)| hi[0] + clear <= a[0] || lo[0] >= b[0] + clear || hi[1] + clear <= a[1] || lo[1] >= b[1] + clear);
            if free && box_fits_in(hole, lo, hi, clear) {
                return Some([x, y]);
            }
            x += step;
        }
        y += step;
    }
    None
}

/// Puts the tallest parts first (the widest when the rows run up the sheet): `bounds` gives the
/// box around a part.
pub fn sort_tallest_first<T>(sized: &mut [T], along_x: bool, bounds: impl Fn(&T) -> (P, P)) {
    sized.sort_by(|a, b| {
        let height = |x: &T| {
            let (lo, hi) = bounds(x);
            if along_x {
                hi[1] - lo[1]
            } else {
                hi[0] - lo[0]
            }
        };
        height(b).total_cmp(&height(a))
    });
}

/// Whether a box, grown by `clear` all round, lies wholly inside a hole: its corners are in, none
/// of the hole's corners is in it, and no side of the hole crosses it.
pub fn box_fits_in(hole: &Path, lo: P, hi: P, clear: f64) -> bool {
    // A hair inside, so a box exactly touching the hole's side still counts as in.
    let e = 1e-7;
    let (a, b) = ([lo[0] - clear + e, lo[1] - clear + e], [hi[0] + clear - e, hi[1] + clear - e]);
    let corners = [a, [b[0], a[1]], b, [a[0], b[1]]];
    if !corners.iter().all(|c| geom::inside_even_odd(std::iter::once(hole), *c)) {
        return false;
    }
    if hole.pts.iter().any(|p| p[0] > a[0] && p[0] < b[0] && p[1] > a[1] && p[1] < b[1]) {
        return false;
    }
    let cross = |p: P, q: P, r: P, s: P| {
        let d = |a: P, b: P, c: P| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        let (d1, d2, d3, d4) = (d(r, s, p), d(r, s, q), d(p, q, r), d(p, q, s));
        (d1 > 0.0) != (d2 > 0.0) && (d3 > 0.0) != (d4 > 0.0)
    };
    let sides = [(corners[0], corners[1]), (corners[1], corners[2]), (corners[2], corners[3]), (corners[3], corners[0])];
    !hole.segments().any(|(p, q)| sides.iter().any(|(r, t)| cross(p, q, *r, *t)))
}

/// The most copies nesting fills the room left with.
pub const MOST_FILL: usize = 1000;

/// The nester's resolution at first, in millimetres, and its inches per millimetre.
pub const RESOLUTION_MM: f64 = 0.5;
pub const INCH_PER_MM: f64 = 0.03937007874;

/// How many grid cells nesting by shape lays across the sheet's longer side (Burin's choice, so
/// a nest takes a moment rather than minutes).
pub const SHAPE_CELLS: f64 = 200.0;

/// The step a part gets when it may not turn: a full turn.
pub const NO_TURN: f64 = 360.0;
