//! Nesting: laying parts out on a sheet, or in an outline, with the least waste. The places are
//! worked out here, on plain boxes and outlines; the program moves the shapes to them.

use crate::geom::{self, Path, P};

/// The sheet being filled: its size, and the outlines on it to keep clear of.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet {
    pub w: f64,
    pub h: f64,
    pub there: Vec<Path>,
}

/// How a nesting run lays the parts out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// The gap kept free along the sheet's sides, or along the outline nested in.
    pub border: f64,
    /// The gap kept between two parts.
    pub clear: f64,
    /// The corner nesting starts in: a right one, a top one.
    pub from_right: bool,
    pub from_top: bool,
    /// The rows run along X, not up the sheet.
    pub along_x: bool,
    /// The angle parts may turn by, in degrees; 0 when they may not turn.
    pub turn_step: f64,
    /// By shape, a part may be mirrored.
    pub mirror: bool,
    /// Smaller parts may go into the holes of bigger ones.
    pub part_in_part: bool,
    /// How far apart the places tried are, in a hole or in an outline.
    pub resolution: f64,
}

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

/// The cells of a grid, a row of them being 64-bit words with a bit a cell, set where the cell is
/// not free.
type Rows = Vec<Vec<u64>>;

/// A place on the grid of a sheet: the sheet, then the way the part lies, then its cell.
type Place = (usize, (usize, usize, usize));

/// One way a part may lie: how it is turned and whether it is mirrored, and the cells its
/// material touches as runs (row, first cell, past the last) from its own corner `origin`.
struct Way {
    turn: f64,
    flip: bool,
    origin: P,
    pw: usize,
    ph: usize,
    runs: Vec<(usize, usize, usize)>,
}

/// The grid nesting by shape draws on: cells over the sheet, or over the box of the outline
/// chosen, about 200 across.
struct ShapeGrid {
    /// Where the grid starts, on the sheet.
    lo: P,
    cell: f64,
    nx: usize,
    ny: usize,
    words: usize,
    /// How far from a cell's middle its corner is.
    reach: f64,
    /// Half the tool's gap, which each part is grown by.
    pad: f64,
    /// The sheet's width and height, and its border.
    sheet: P,
    border: f64,
    along_x: bool,
    from_right: bool,
    from_top: bool,
}

/// Takes the cells a way of lying needs, at a place.
fn take_cells(sheets: &mut [Rows], ways: &[Way], (si, (w, ox, oy)): Place) {
    for (y, a, b) in &ways[w].runs {
        fill_cells(&mut sheets[si], oy + y, ox + a, ox + b);
    }
}

impl ShapeGrid {
    fn new(sheet: &Sheet, outline: Option<&Path>, set: &Settings) -> ShapeGrid {
        let (jw, jh) = (sheet.w, sheet.h);
        let (area_lo, area_hi) = match outline.and_then(|o| geom::bbox(std::slice::from_ref(o))) {
            Some(b) => b,
            None => ([0.0, 0.0], [jw, jh]),
        };
        let span = (area_hi[0] - area_lo[0]).max(area_hi[1] - area_lo[1]);
        let cell = (span / SHAPE_CELLS).max(1e-4);
        let (nx, ny) = (((area_hi[0] - area_lo[0]) / cell).ceil() as usize + 1, ((area_hi[1] - area_lo[1]) / cell).ceil() as usize + 1);
        ShapeGrid {
            lo: area_lo,
            cell,
            nx,
            ny,
            words: nx.div_ceil(64),
            reach: cell * std::f64::consts::FRAC_1_SQRT_2,
            pad: set.clear / 2.0,
            sheet: [jw, jh],
            border: set.border,
            along_x: set.along_x,
            from_right: set.from_right,
            from_top: set.from_top,
        }
    }

    fn centre(&self, ix: usize, iy: usize) -> P {
        cell_centre(self.lo, self.cell, ix, iy)
    }

    /// A sheet's cells with those that can't be used taken: outside the sheet's border, or
    /// outside the outline.
    fn blank(&self, outline: Option<&Path>) -> Rows {
        let (jw, jh, border, reach) = (self.sheet[0], self.sheet[1], self.border, self.reach);
        let mut rows = vec![vec![0u64; self.words]; self.ny];
        for (iy, row) in rows.iter_mut().enumerate() {
            for ix in 0..self.nx {
                let c = self.centre(ix, iy);
                let bad = match outline {
                    Some(o) => {
                        !geom::inside_even_odd(std::iter::once(o), c)
                            || o.segments().any(|(a, b)| seg_dist(c, a, b) <= (border - self.pad).max(0.0) + reach)
                    }
                    None => c[0] < border + reach || c[1] < border + reach || c[0] > jw - border - reach || c[1] > jh - border - reach,
                };
                if bad {
                    row[ix / 64] |= 1 << (ix % 64);
                }
            }
        }
        rows
    }

    /// Takes the room of what's on the sheet already, `clear` away from it.
    fn claim_existing(&self, rows: &mut [Vec<u64>], there: &[Path], clear: f64) {
        for iy in 0..self.ny {
            for ix in 0..self.nx {
                let c = self.centre(ix, iy);
                let taken = geom::inside_even_odd(there.iter(), c)
                    || there.iter().any(|p| p.segments().any(|(a, b)| seg_dist(c, a, b) <= clear - self.pad + self.reach));
                if taken {
                    fill_cells(rows, iy, ix, ix + 1);
                }
            }
        }
    }

    /// Each way a part may lie, from every turn and mirroring given: the cells it takes as runs
    /// per row. With part in part its holes stay free; without, only its biggest outline counts.
    fn ways(&self, paths: &[Path], centre: P, turns: &[f64], flips: &[bool], part_in_part: bool) -> Vec<Way> {
        let (cell, pad) = (self.cell, self.pad);
        let mut ways = Vec::new();
        for &turn in turns {
            for &flip in flips {
                let sc = turn.to_radians().sin_cos();
                let shape: Vec<Path> =
                    paths.iter().map(|p| Path { pts: p.pts.iter().map(|q| turned(*q, centre, flip, sc)).collect(), ..p.clone() }).collect();
                let Some((sl, sh)) = geom::bbox(&shape) else { continue };
                let origin = [sl[0] - pad - cell, sl[1] - pad - cell];
                let (pw, ph) =
                    (((sh[0] - sl[0] + 2.0 * pad) / cell).ceil() as usize + 3, ((sh[1] - sl[1] + 2.0 * pad) / cell).ceil() as usize + 3);
                let outer: Vec<&Path> = if part_in_part {
                    shape.iter().collect()
                } else {
                    let size = |p: &Path| geom::bbox(std::slice::from_ref(p)).map_or(0.0, |(l, h)| (h[0] - l[0]) * (h[1] - l[1]));
                    let big = shape.iter().map(size).fold(0.0, f64::max);
                    shape.iter().filter(|p| size(p) >= big).collect()
                };
                let runs = self.runs(&shape, &outer, origin, pw, ph);
                ways.push(Way { turn, flip, origin, pw, ph, runs });
            }
        }
        ways
    }

    /// The cells a shape takes in a patch `pw` by `ph` cells that starts at `origin`, as runs:
    /// (row, first cell, past the last).
    fn runs(&self, shape: &[Path], outer: &[&Path], origin: P, pw: usize, ph: usize) -> Vec<(usize, usize, usize)> {
        let mut runs: Vec<(usize, usize, usize)> = Vec::new();
        for py in 0..ph {
            let mut start = None;
            for px in 0..=pw {
                let on = px < pw && {
                    let c = cell_centre(origin, self.cell, px, py);
                    geom::inside_even_odd(outer.iter().copied(), c)
                        || shape.iter().any(|p| p.segments().any(|(a, b)| seg_dist(c, a, b) <= self.pad + self.reach))
                };
                match (on, start) {
                    (true, None) => start = Some(px),
                    (false, Some(a)) => {
                        runs.push((py, a, px));
                        start = None;
                    }
                    _ => {}
                }
            }
        }
        runs
    }

    /// The first place for a part on a sheet, over every way it may lie: the way, then the cell.
    fn find(&self, rows: &[Vec<u64>], ways: &[Way]) -> Option<(usize, usize, usize)> {
        let mut best: Option<(usize, usize, usize, usize)> = None;
        for (w, Way { pw, ph, runs, .. }) in ways.iter().enumerate() {
            if *pw > self.nx || *ph > self.ny {
                continue;
            }
            let (mx, my) = (self.nx - pw, self.ny - ph);
            let (outer_n, inner_n) = if self.along_x { (my, mx) } else { (mx, my) };
            'scan: for o in 0..=outer_n {
                if best.is_some_and(|b| b.0 < o) {
                    break;
                }
                for i in 0..=inner_n {
                    let (ox, oy) = if self.along_x { (i, o) } else { (o, i) };
                    let ox = if self.from_right { mx - ox } else { ox };
                    let oy = if self.from_top { my - oy } else { oy };
                    if runs.iter().all(|(y, a, b)| cells_free(rows, oy + y, ox + a, ox + b)) {
                        if best.is_none_or(|b| (o, i) < (b.0, b.1)) {
                            best = Some((o, i, w, ox * 100_000 + oy));
                        }
                        break 'scan;
                    }
                }
            }
        }
        best.map(|(_, _, w, packed)| (w, packed / 100_000, packed % 100_000))
    }

    /// The first sheet with room for the part, or a fresh one made for it when `may_add` says a
    /// new sheet may be started.
    fn first_spot(&self, sheets: &mut Vec<Rows>, ways: &[Way], may_add: bool) -> Option<Place> {
        let mut spot = None;
        for (si, rows) in sheets.iter().enumerate() {
            if let Some(found) = self.find(rows, ways) {
                spot = Some((si, found));
                break;
            }
        }
        if spot.is_none() && may_add {
            let fresh = self.blank(None);
            if let Some(found) = self.find(&fresh, ways) {
                sheets.push(fresh);
                spot = Some((sheets.len() - 1, found));
            }
        }
        spot
    }

    /// Takes the room of the first place, and, if the part fills the room left, of as many places
    /// again for its copies as there are (up to `MOST_FILL` copies in all, counted in `copied`).
    fn take_places(&self, sheets: &mut [Rows], ways: &[Way], first: Place, fills: bool, copied: &mut usize) -> Vec<Place> {
        let mut places = vec![first];
        take_cells(sheets, ways, first);
        if fills {
            let mut k = 0;
            while k < sheets.len() && *copied < MOST_FILL {
                match self.find(&sheets[k], ways) {
                    Some(found) => {
                        take_cells(sheets, ways, (k, found));
                        places.push((k, found));
                        *copied += 1;
                    }
                    None => k += 1,
                }
            }
        }
        places
    }
}

/// Where parts go on a sheet when nesting in rows: around what's there already, each at the
/// first free place, or on a clear sheet in plain rows, ready to saw apart.
struct Placer {
    corner: Corner,
    /// What is taken on each sheet, the one being filled first.
    boards: Vec<Board>,
    /// Around what's there already.
    around: bool,
    along_x: bool,
    /// The sheet's room along the rows, and across them.
    primary: f64,
    secondary: f64,
    clear: f64,
    /// The plain rows: where the next part goes along the row, where the row starts, how deep it
    /// is, and the sheet it is on.
    u: f64,
    v: f64,
    row: f64,
    sheet: usize,
}

/// Where `Placer::lay` put a part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Laid {
    /// Its bottom left corner on the sheet, and the sheet: 0 for the one being filled, the others
    /// new ones after it.
    pub to: P,
    pub on: usize,
    /// It fits across the sheet, give or take a hair.
    fits: bool,
    /// It fits across the sheet exactly, so it counts as placed.
    pub whole: bool,
}

impl Placer {
    fn new(sheet: &Sheet, set: &Settings) -> Placer {
        let corner = Corner::new(sheet.w, sheet.h, set.border, (set.from_right, set.from_top), set.along_x);
        let there: Vec<(P, P)> =
            sheet.there.iter().filter_map(|p| geom::bbox(std::slice::from_ref(p))).map(|(lo, hi)| corner.on_board(lo, hi)).collect();
        let (w, h) = (sheet.w - 2.0 * set.border, sheet.h - 2.0 * set.border);
        let (primary, secondary) = if set.along_x { (w, h) } else { (h, w) };
        Placer {
            boards: vec![corner.board(there.clone())],
            around: !there.is_empty(),
            corner,
            along_x: set.along_x,
            primary,
            secondary,
            clear: set.clear,
            u: 0.0,
            v: 0.0,
            row: 0.0,
            sheet: 0,
        }
    }

    /// Puts down a part `size` wide and high.
    fn lay(&mut self, size: P) -> Laid {
        let (run, depth) = if self.along_x { (size[0], size[1]) } else { (size[1], size[0]) };
        let fits = run <= self.primary + crate::geom::SAME && depth <= self.secondary + crate::geom::SAME;
        let (to, on) = if self.around && fits {
            let mut k = 0;
            loop {
                if k == self.boards.len() {
                    self.boards.push(self.corner.board(Vec::new()));
                }
                if let Some(to) = self.corner.take(&mut self.boards[k], size, self.clear) {
                    break (to, k);
                }
                k += 1;
            }
        } else {
            if self.u > 0.0 && self.u + run > self.primary {
                self.u = 0.0;
                self.v += self.row + self.clear;
                self.row = 0.0;
            }
            // No room left on this sheet: start the next one.
            if self.v > 0.0 && self.v + depth > self.secondary {
                self.sheet += 1;
                self.u = 0.0;
                self.v = 0.0;
                self.row = 0.0;
            }
            let at = [self.u, self.v];
            self.u += run + self.clear;
            self.row = self.row.max(depth);
            while self.boards.len() <= self.sheet {
                self.boards.push(self.corner.board(Vec::new()));
            }
            self.boards[self.sheet].taken.push((at, [at[0] + run, at[1] + depth]));
            (self.corner.on_sheet(at, size), self.sheet)
        };
        Laid { to, on, fits, whole: run <= self.primary && depth <= self.secondary }
    }

    /// Whether the plain rows run past the sheet's far side.
    fn over(&self) -> bool {
        self.v + self.row > self.secondary
    }
}

/// A part nested by its true shape.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shape {
    /// Its closed outlines, holes among them.
    pub outlines: Vec<Path>,
    /// It may be turned and mirrored.
    pub may_turn: bool,
    /// Copies of it fill the room left.
    pub fills: bool,
}

/// One place of a part nested by shape: the part is mirrored if `flip` and turned by `turn`
/// degrees about its middle (see `turned`), then moved by `shift`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapePlace {
    /// 0 for the sheet being filled, the others new ones after it.
    pub sheet: usize,
    pub turn: f64,
    pub flip: bool,
    pub shift: P,
}

/// Where a part nested by shape went: the first place is its own, the others are for copies of it.
#[derive(Clone, Debug, PartialEq)]
pub struct ShapeLaid {
    /// Which of the parts given.
    pub part: usize,
    /// The middle it turns about.
    pub centre: P,
    pub places: Vec<ShapePlace>,
}

/// What nesting by shape found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ByShape {
    /// The parts that found room, in the order they were placed.
    pub laid: Vec<ShapeLaid>,
    /// How many found none.
    pub left_out: usize,
    /// How many sheets are used.
    pub sheets: usize,
}

/// Nests by true shape. The sheet (or the `outline` to nest in) and each part are drawn on a grid
/// of cells, about 200 across the sheet; a part's cells are those its material touches, grown by
/// half the gap between parts, so two parts never come closer than the gap. Biggest parts first,
/// each in every allowed turn (and mirrored, if asked) goes to the first free place from the chosen
/// corner, in rows along the chosen direction; the turn that lands earliest wins. With part in
/// part, holes stay free for smaller parts; without, a part is filled in. A part with no room
/// left starts a new sheet (or, in an outline, is left out).
pub fn by_shape(parts: &[Shape], sheet: &Sheet, outline: Option<&Path>, set: &Settings) -> ByShape {
    let grid = ShapeGrid::new(sheet, outline, set);
    // A part with nothing closed is left alone. What fills the room left comes last, and the
    // biggest first.
    let area = |s: &Shape| geom::bbox(&s.outlines).map_or(0.0, |(l, h)| (h[0] - l[0]) * (h[1] - l[1]));
    let mut order: Vec<(usize, f64)> =
        parts.iter().enumerate().filter(|(_, s)| !s.outlines.is_empty()).map(|(i, s)| (i, area(s))).collect();
    order.sort_by(|a, b| parts[a.0].fills.cmp(&parts[b.0].fills).then(b.1.total_cmp(&a.1)));
    let step = if set.turn_step > 0.0 { set.turn_step } else { NO_TURN };
    let turns: Vec<f64> = (0..).map(|k| k as f64 * step).take_while(|a| *a < NO_TURN - geom::SAME).collect();
    let flips: &[bool] = if set.mirror { &[false, true] } else { &[false] };
    let mut sheets: Vec<Rows> = vec![grid.blank(outline)];
    // What's on the sheet already takes its room first.
    if !sheet.there.is_empty() {
        grid.claim_existing(&mut sheets[0], &sheet.there, set.clear);
    }
    let mut out = ByShape::default();
    let mut copied = 0;
    for (i, _) in order {
        let part = &parts[i];
        // A part with no points takes no room.
        let Some((lo, hi)) = geom::bbox(&part.outlines) else { continue };
        let centre = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
        let (turns, flips): (&[f64], &[bool]) = if part.may_turn { (&turns, flips) } else { (&[0.0], &[false]) };
        let ways = grid.ways(&part.outlines, centre, turns, flips, set.part_in_part);
        // The first place for it on a sheet; none and it's left out.
        let Some(first) = grid.first_spot(&mut sheets, &ways, outline.is_none()) else {
            out.left_out += 1;
            continue;
        };
        // Each place it takes: the first for itself, the others for its copies if it fills the room left.
        let places = grid.take_places(&mut sheets, &ways, first, part.fills, &mut copied);
        let places = places.into_iter().map(|(sheet, (w, ox, oy))| {
            let Way { turn, flip, origin, .. } = &ways[w];
            let to = [grid.lo[0] + ox as f64 * grid.cell, grid.lo[1] + oy as f64 * grid.cell];
            ShapePlace { sheet, turn: *turn, flip: *flip, shift: [to[0] - origin[0], to[1] - origin[1]] }
        });
        out.laid.push(ShapeLaid { part: i, centre, places: places.collect() });
    }
    out.sheets = sheets.len();
    out
}

/// A part nested by the box around it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BoxPart {
    pub lo: P,
    pub hi: P,
    /// Copies of it fill the room left.
    pub fills: bool,
}

/// A copy that fills the room left in the rows: of which part, its bottom left corner, its sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowCopy {
    pub part: usize,
    pub to: P,
    pub sheet: usize,
}

/// What nesting in rows found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InRows {
    /// Where each part goes, in the order given.
    pub laid: Vec<Laid>,
    /// The copies that fill the room left, in the order they are made.
    pub copies: Vec<RowCopy>,
    /// The rows run past the sheet's far side.
    pub over: bool,
}

/// Lays the parts out in rows from the chosen corner, in the order given, around what's on the
/// sheet already. Those with no room go on new sheets. Then the room left is filled with copies
/// of the parts that ask for it, `MOST_FILL` at most.
pub fn in_rows(parts: &[BoxPart], sheet: &Sheet, set: &Settings) -> InRows {
    let mut placer = Placer::new(sheet, set);
    let mut laid = Vec::new();
    let mut filler: Vec<(usize, P)> = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        let size = [part.hi[0] - part.lo[0], part.hi[1] - part.lo[1]];
        let put = placer.lay(size);
        if part.fills && put.fits {
            filler.push((i, size));
        }
        laid.push(put);
    }
    let mut copies = Vec::new();
    for (part, size) in filler {
        for (on, board) in placer.boards.iter_mut().enumerate() {
            while copies.len() < MOST_FILL {
                let Some(to) = placer.corner.take(board, size, placer.clear) else { break };
                copies.push(RowCopy { part, to, sheet: on });
            }
        }
    }
    InRows { laid, copies, over: placer.over() }
}
