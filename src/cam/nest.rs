//! Nesting: laying parts out on a sheet, or in an outline, with the least waste. The places are
//! worked out here, on plain boxes and outlines; the program moves the shapes to them.

use crate::geom::{self, Path, P};

/// The most copies nesting fills the room left with.
const MOST_FILL: usize = 1000;

/// The nester's resolution at first, in millimetres.
pub const RESOLUTION_MM: f64 = 0.5;
/// How many inches a millimetre is, to show that resolution in inches.
pub const INCH_PER_MM: f64 = 0.03937007874;

/// How many grid cells nesting by shape lays across the sheet's longer side (Burin's choice, so
/// a nest takes a moment rather than minutes).
const SHAPE_CELLS: f64 = 200.0;

/// The step a part gets when it may not turn: a full turn.
const NO_TURN: f64 = 360.0;

/// The rounding slack when a box is tried against the board's edge or against another box, in the board's unit of length.
const FIT_SLACK: f64 = 1e-9;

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
struct Board {
    run: f64,
    depth: f64,
    taken: Vec<(P, P)>,
}

impl Board {
    fn spot(&self, run: f64, depth: f64, clear: f64) -> Option<P> {
        // A box sits on the edge, or just past another one.
        let mut rows: Vec<f64> = std::iter::once(0.0).chain(self.taken.iter().map(|t| t.1[1] + clear)).filter(|v| *v >= 0.0).collect();
        rows.sort_by(f64::total_cmp);
        rows.dedup();
        for v in rows {
            if v + depth > self.depth + FIT_SLACK {
                break;
            }
            let beside: Vec<&(P, P)> =
                self.taken.iter().filter(|(lo, hi)| lo[1] < v + depth + clear - FIT_SLACK && hi[1] + clear > v + FIT_SLACK).collect();
            let mut u = 0.0;
            while u + run <= self.run + FIT_SLACK {
                match beside.iter().find(|(lo, hi)| lo[0] < u + run + clear - FIT_SLACK && hi[0] + clear > u + FIT_SLACK) {
                    Some((_, hi)) => u = hi[0] + clear,
                    None => return Some([u, v]),
                }
            }
        }
        None
    }
}

/// How a box on a sheet turns into one on its `Board`, and back.
#[derive(Clone, Copy)]
struct Corner {
    w: f64,
    h: f64,
    border: f64,
    right: bool,
    top: bool,
    along_x: bool,
}

impl Corner {
    /// The corner of a sheet `w` by `h` with a `border` kept free: a right one, a top one, and
    /// whether the rows run along X.
    fn new(w: f64, h: f64, border: f64, (right, top): (bool, bool), along_x: bool) -> Corner {
        Corner { w, h, border, right, top, along_x }
    }

    fn on_board(&self, lo: P, hi: P) -> (P, P) {
        let x = if self.right { [self.w - hi[0], self.w - lo[0]] } else { [lo[0], hi[0]] };
        let y = if self.top { [self.h - hi[1], self.h - lo[1]] } else { [lo[1], hi[1]] };
        let (u, v) = if self.along_x { (x, y) } else { (y, x) };
        ([u[0] - self.border, v[0] - self.border], [u[1] - self.border, v[1] - self.border])
    }

    /// The bottom left corner, on the sheet, of a box `size` wide and high at `at` on the board.
    fn on_sheet(&self, at: P, size: P) -> P {
        let (x, y) = if self.along_x { (at[0], at[1]) } else { (at[1], at[0]) };
        let (x, y) = (x + self.border, y + self.border);
        [if self.right { self.w - x - size[0] } else { x }, if self.top { self.h - y - size[1] } else { y }]
    }

    fn board(&self, taken: Vec<(P, P)>) -> Board {
        let (w, h) = (self.w - 2.0 * self.border, self.h - 2.0 * self.border);
        let (run, depth) = if self.along_x { (w, h) } else { (h, w) };
        Board { run, depth, taken }
    }

    /// The first free place on the board for a box `size` wide and high, `clear` away from the
    /// others: taken, and given as its bottom left corner on the sheet.
    fn take(&self, board: &mut Board, size: P, clear: f64) -> Option<P> {
        let (run, depth) = if self.along_x { (size[0], size[1]) } else { (size[1], size[0]) };
        let at = board.spot(run, depth, clear)?;
        board.taken.push((at, [at[0] + run, at[1] + depth]));
        Some(self.on_sheet(at, size))
    }
}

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
        let fits = run <= self.primary + geom::SAME && depth <= self.secondary + geom::SAME;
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

/// A part that went into a hole of another: which of the parts given, its host as a place in
/// `Hosting::order`, and its bottom left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guest {
    pub part: usize,
    pub host: usize,
    pub at: P,
}

/// What part in part found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hosting {
    /// The parts left to lay out, tallest first.
    pub order: Vec<usize>,
    /// The parts in holes, in the order they went in.
    pub guests: Vec<Guest>,
}

/// A point of a part turned about `centre` by the angle whose sine and cosine are `(s, k)`, after
/// being mirrored across `centre` if `flip`.
pub fn turned(p: P, centre: P, flip: bool, (s, k): (f64, f64)) -> P {
    let x = if flip { centre[0] - (p[0] - centre[0]) } else { p[0] };
    let (dx, dy) = (x - centre[0], p[1] - centre[1]);
    [centre[0] + dx * k - dy * s, centre[1] + dx * s + dy * k]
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

/// The turn, in steps of the settings' angle, that makes a part's row shallowest while it still
/// fits across the sheet (the smallest box when no turn fits): in degrees about `c`, for a part
/// with the points `pts`. None when the part is best left as it lies.
pub fn row_turn(pts: &[P], c: P, sheet: &Sheet, set: &Settings) -> Option<f64> {
    let (w, h) = (sheet.w - 2.0 * set.border, sheet.h - 2.0 * set.border);
    let (primary, secondary) = if set.along_x { (w, h) } else { (h, w) };
    // A step at or below 0 is a full turn (360), which is no turning.
    let step = if set.turn_step > 0.0 { set.turn_step } else { NO_TURN };
    // Turns half a turn apart give the same box, so the first half turn is enough.
    let turns: Vec<f64> = (0..).map(|k| k as f64 * step).take_while(|a| *a < (NO_TURN / 2.0).max(step) - geom::SAME).collect();
    let size = |a: f64| {
        let (s, k) = a.to_radians().sin_cos();
        let (mut l, mut g) = ([f64::MAX; 2], [f64::MIN; 2]);
        for p in pts {
            let (x, y) = (p[0] - c[0], p[1] - c[1]);
            let q = [x * k - y * s, x * s + y * k];
            l = [l[0].min(q[0]), l[1].min(q[1])];
            g = [g[0].max(q[0]), g[1].max(q[1])];
        }
        let (bw, bh) = (g[0] - l[0], g[1] - l[1]);
        if set.along_x {
            (bw, bh)
        } else {
            (bh, bw)
        }
    };
    let fits = |a: &f64| {
        let (run, depth) = size(*a);
        run <= primary + geom::SAME && depth <= secondary + geom::SAME
    };
    let best = turns.iter().copied().filter(fits).min_by(|a, b| size(*a).1.total_cmp(&size(*b).1).then(a.total_cmp(b))).or_else(|| {
        turns.iter().copied().min_by(|a, b| {
            let (ra, da) = size(*a);
            let (rb, db) = size(*b);
            (ra * da).total_cmp(&(rb * db))
        })
    });
    best.filter(|a| a.abs() > geom::SAME)
}

/// The holes among a part's closed outlines: those inside its biggest.
pub fn holes_among(closed: Vec<Path>) -> Vec<Path> {
    let size = |p: &Path| geom::bbox(std::slice::from_ref(p)).map_or(0.0, |(l, h)| (h[0] - l[0]) * (h[1] - l[1]));
    let Some(outer) = closed.iter().map(size).fold(None, |m: Option<f64>, s| Some(m.map_or(s, |m| m.max(s)))) else {
        return Vec::new();
    };
    closed.into_iter().filter(|p| size(p) < outer).collect()
}

/// Part in part: smaller parts go into the holes of bigger ones first, where they stay as their
/// host moves. `holes` gives each part's holes. What fills the room left has nothing to do in a
/// hole. Places in a hole are tried the settings' resolution apart, coarser only for a very big
/// hole.
pub fn in_holes(parts: &[BoxPart], holes: &[Vec<Path>], set: &Settings) -> Hosting {
    let mut by_area: Vec<usize> = (0..parts.len()).collect();
    by_area.sort_by(|a, b| {
        let area = |x: &BoxPart| (x.hi[0] - x.lo[0]) * (x.hi[1] - x.lo[1]);
        area(&parts[*b]).total_cmp(&area(&parts[*a]))
    });
    let mut guests: Vec<Guest> = Vec::new();
    let mut taken: Vec<Vec<(P, P)>> = vec![Vec::new(); by_area.len()];
    let mut is_guest = vec![false; by_area.len()];
    for g in 1..by_area.len() {
        let part = &parts[by_area[g]];
        if part.fills {
            continue;
        }
        let (glo, ghi) = (part.lo, part.hi);
        let size = (ghi[0] - glo[0], ghi[1] - glo[1]);
        let spot = (0..g).filter(|h| !is_guest[*h]).find_map(|h| {
            holes[by_area[h]].iter().find_map(|hole| hole_spot(hole, &taken[h], size, set.clear, set.resolution)).map(|at| (h, at))
        });
        if let Some((h, [x, y])) = spot {
            taken[h].push(([x, y], [x + size.0, y + size.1]));
            is_guest[g] = true;
            guests.push(Guest { part: by_area[g], host: h, at: [x, y] });
        }
    }
    // The hosts keep their place in the order; guests leave it.
    let mut order: Vec<usize> = by_area.iter().enumerate().filter(|(k, _)| !is_guest[*k]).map(|(_, i)| *i).collect();
    sort_tallest_first(&mut order, set.along_x, |i| (parts[*i].lo, parts[*i].hi));
    // Guests named by their host's place among the parts left, to follow it.
    for guest in guests.iter_mut() {
        let host = by_area[guest.host];
        guest.host = order.iter().position(|i| *i == host).unwrap_or(usize::MAX);
    }
    Hosting { order, guests }
}

/// The first place in a hole for a box `gw` wide and `gh` high, `clear` from the hole's side and
/// from the boxes already `taken` in it, as the box's bottom left corner.
fn hole_spot(hole: &Path, taken: &[(P, P)], (gw, gh): (f64, f64), clear: f64, resolution: f64) -> Option<P> {
    let (hl, hh) = geom::bbox(std::slice::from_ref(hole))?;
    let step = search_step(hl, hh, resolution);
    let mut y = hl[1] + clear;
    while y + gh + clear <= hh[1] + geom::SAME {
        let mut x = hl[0] + clear;
        while x + gw + clear <= hh[0] + geom::SAME {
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

/// Fills an outline instead of the sheet: biggest parts first, each at the first place from the
/// chosen corner where its box, kept the border gap from the outline and the gap between parts
/// from those already in, fits wholly inside. Places are tried the settings' resolution apart,
/// coarser only for a very big outline. Gives each part, in the order they were tried, with the
/// bottom left corners it takes: one for itself, then those of its copies when it fills the room
/// left (`MOST_FILL` at most), none when it doesn't fit. None for an outline with no points.
pub fn in_outline(parts: &[BoxPart], outline: &Path, set: &Settings) -> Option<Vec<(usize, Vec<P>)>> {
    let (border, clear) = (set.border, set.clear);
    let (ol, oh) = geom::bbox(std::slice::from_ref(outline))?;
    let step = search_step(ol, oh, set.resolution);
    let mut by_area: Vec<usize> = (0..parts.len()).collect();
    by_area.sort_by(|a, b| {
        let area = |x: &BoxPart| (x.hi[0] - x.lo[0]) * (x.hi[1] - x.lo[1]);
        parts[*a].fills.cmp(&parts[*b].fills).then(area(&parts[*b]).total_cmp(&area(&parts[*a])))
    });
    let (from_right, from_top) = (set.from_right, set.from_top);
    let mut taken: Vec<(P, P)> = Vec::new();
    let mut out = Vec::new();
    for i in by_area {
        let BoxPart { lo, hi, fills: filling } = parts[i];
        let (bw, bh) = (hi[0] - lo[0], hi[1] - lo[1]);
        let (nx, ny) = (((oh[0] - ol[0] - bw) / step).floor().max(-1.0) as i64, ((oh[1] - ol[1] - bh) / step).floor().max(-1.0) as i64);
        let at = |ix: i64, iy: i64| {
            let x = if from_right { oh[0] - bw - ix as f64 * step } else { ol[0] + ix as f64 * step };
            let y = if from_top { oh[1] - bh - iy as f64 * step } else { ol[1] + iy as f64 * step };
            [x, y]
        };
        let fits = |p: P, taken: &[(P, P)]| {
            let (a, b) = (p, [p[0] + bw, p[1] + bh]);
            taken.iter().all(|(c, d)| b[0] + clear <= c[0] || a[0] >= d[0] + clear || b[1] + clear <= c[1] || a[1] >= d[1] + clear)
                && box_fits_in(outline, a, b, border)
        };
        // Rows along the nesting direction, from the chosen corner; copies that fill the room
        // left go on from where the one before went.
        let (outer_n, inner_n) = if set.along_x { (ny, nx) } else { (nx, ny) };
        let (mut outer, mut inner) = (0, 0);
        let mut places: Vec<P> = Vec::new();
        'search: while outer <= outer_n {
            while inner <= inner_n {
                let p = if set.along_x { at(inner, outer) } else { at(outer, inner) };
                if fits(p, &taken) {
                    taken.push((p, [p[0] + bw, p[1] + bh]));
                    places.push(p);
                    if !filling || places.len() >= MOST_FILL {
                        break 'search;
                    }
                }
                inner += 1;
            }
            inner = 0;
            outer += 1;
        }
        out.push((i, places));
    }
    Some(out)
}

/// How far a point is from a segment.
fn seg_dist(p: P, a: P, b: P) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l = dx * dx + dy * dy;
    let t = if l > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
}

/// Whether the cells `a` to `b` (past the last) of row `y` are all free.
fn cells_free(rows: &[Vec<u64>], y: usize, a: usize, b: usize) -> bool {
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
fn fill_cells(rows: &mut [Vec<u64>], y: usize, a: usize, b: usize) {
    for i in a..b {
        rows[y][i / 64] |= 1 << (i % 64);
    }
}

/// The middle of cell (`ix`, `iy`) of a grid of cells `cell` wide that starts at `origin`.
fn cell_centre(origin: P, cell: f64, ix: usize, iy: usize) -> P {
    [origin[0] + (ix as f64 + 0.5) * cell, origin[1] + (iy as f64 + 0.5) * cell]
}

/// The step, between places tried in a box from `lo` to `hi`, at the nester's `resolution`:
/// coarser only for a very big box.
fn search_step(lo: P, hi: P, resolution: f64) -> f64 {
    let cells = ((hi[0] - lo[0]) / resolution) * ((hi[1] - lo[1]) / resolution);
    resolution * (cells / 40_000.0).sqrt().max(1.0)
}

/// Whether a box, grown by `clear` all round, lies wholly inside a hole: its corners are in, none
/// of the hole's corners is in it, and no side of the hole crosses it.
fn box_fits_in(hole: &Path, lo: P, hi: P, clear: f64) -> bool {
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

/// Takes the cells a way of lying needs, at a place.
fn take_cells(sheets: &mut [Rows], ways: &[Way], (si, (w, ox, oy)): Place) {
    for (y, a, b) in &ways[w].runs {
        fill_cells(&mut sheets[si], oy + y, ox + a, ox + b);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A rectangle from `lo` to `hi`, as a closed outline.
    fn boxed(lo: P, hi: P) -> Path {
        Path::closed(vec![lo, [hi[0], lo[1]], hi, [lo[0], hi[1]]])
    }

    fn part(lo: P, hi: P) -> BoxPart {
        BoxPart { lo, hi, fills: false }
    }

    fn sheet(w: f64, h: f64) -> Sheet {
        Sheet { w, h, there: Vec::new() }
    }

    /// From the bottom left corner, rows along X, no gaps, no turning.
    fn plain() -> Settings {
        Settings {
            border: 0.0,
            clear: 0.0,
            from_right: false,
            from_top: false,
            along_x: true,
            turn_step: 0.0,
            mirror: false,
            part_in_part: false,
            resolution: 1.0,
        }
    }

    fn tos(found: &InRows) -> Vec<(P, usize)> {
        found.laid.iter().map(|l| (l.to, l.on)).collect()
    }

    #[test]
    fn a_board_gives_the_first_free_place_past_what_is_taken() {
        let mut board = Board { run: 10.0, depth: 10.0, taken: Vec::new() };
        assert_eq!(board.spot(3.0, 2.0, 1.0), Some([0.0, 0.0]));
        board.taken.push(([0.0, 0.0], [4.0, 3.0]));
        assert_eq!(board.spot(3.0, 2.0, 1.0), Some([5.0, 0.0]));
        // Too long to go beside it: on the next row, the gap above it.
        assert_eq!(board.spot(8.0, 2.0, 1.0), Some([0.0, 4.0]));
        assert_eq!(board.spot(11.0, 2.0, 1.0), None);
    }

    #[test]
    fn a_corner_turns_a_box_onto_its_board_and_back() {
        // From the top right, rows up the sheet, on a sheet 20 by 10 with a border of 1.
        let corner = Corner::new(20.0, 10.0, 1.0, (true, true), false);
        let (lo, hi) = corner.on_board([14.0, 6.0], [19.0, 9.0]);
        assert_eq!((lo, hi), ([0.0, 0.0], [3.0, 5.0]));
        assert_eq!(corner.on_sheet(lo, [5.0, 3.0]), [14.0, 6.0]);
        let board = corner.board(Vec::new());
        assert_eq!((board.run, board.depth), (8.0, 18.0));
    }

    #[test]
    fn cells_are_taken_and_found_free_across_words() {
        let mut rows = vec![vec![0u64; 3]; 2];
        assert!(cells_free(&rows, 1, 0, 192));
        fill_cells(&mut rows, 1, 60, 70);
        assert!(cells_free(&rows, 1, 0, 60));
        assert!(!cells_free(&rows, 1, 59, 61));
        assert!(!cells_free(&rows, 1, 69, 130));
        assert!(cells_free(&rows, 1, 70, 192));
        assert!(cells_free(&rows, 0, 0, 192));
    }

    #[test]
    fn a_point_turns_about_a_centre_after_mirroring() {
        let quarter = 90f64.to_radians().sin_cos();
        let p = turned([3.0, 1.0], [1.0, 1.0], false, quarter);
        assert!((p[0] - 1.0).abs() < 1e-12 && (p[1] - 3.0).abs() < 1e-12);
        let p = turned([3.0, 1.0], [1.0, 1.0], true, quarter);
        assert!((p[0] - 1.0).abs() < 1e-12 && (p[1] + 1.0).abs() < 1e-12);
        assert_eq!(turned([3.0, 2.0], [1.0, 1.0], true, (0.0, 1.0)), [-1.0, 2.0]);
    }

    #[test]
    fn the_search_step_is_coarser_only_for_a_very_big_box() {
        assert_eq!(search_step([0.0, 0.0], [10.0, 10.0], 0.5), 0.5);
        // 400 by 400 at 0.5 is 640,000 places, 16 times too many: steps 4 times as long.
        assert_eq!(search_step([0.0, 0.0], [400.0, 400.0], 0.5), 2.0);
    }

    #[test]
    fn a_box_fits_in_a_hole_only_wholly_inside() {
        let hole = boxed([0.0, 0.0], [10.0, 10.0]);
        assert!(box_fits_in(&hole, [1.0, 1.0], [9.0, 9.0], 1.0));
        assert!(!box_fits_in(&hole, [1.0, 1.0], [9.0, 9.0], 1.5));
        assert!(!box_fits_in(&hole, [8.0, 8.0], [11.0, 9.0], 0.0));
        // An L: the box's corners are all inside, but the inner corner of the L is in the box.
        let l = Path::closed(vec![[0.0, 0.0], [10.0, 0.0], [10.0, 4.0], [4.0, 4.0], [4.0, 10.0], [0.0, 10.0]]);
        assert!(box_fits_in(&l, [1.0, 1.0], [3.0, 9.0], 0.0));
        assert!(!box_fits_in(&l, [1.0, 1.0], [5.0, 5.0], 0.0));
    }

    #[test]
    fn the_tallest_parts_come_first_and_equal_ones_keep_their_order() {
        let mut parts = vec![(0, [2.0, 3.0]), (1, [5.0, 1.0]), (2, [1.0, 3.0]), (3, [4.0, 4.0])];
        sort_tallest_first(&mut parts, true, |p| ([0.0, 0.0], p.1));
        assert_eq!(parts.iter().map(|p| p.0).collect::<Vec<_>>(), [3, 0, 2, 1]);
        sort_tallest_first(&mut parts, false, |p| ([0.0, 0.0], p.1));
        assert_eq!(parts.iter().map(|p| p.0).collect::<Vec<_>>(), [1, 3, 0, 2]);
    }

    #[test]
    fn rows_start_a_new_row_when_the_sheet_is_full_across() {
        let parts = [part([3.0, 3.0], [7.0, 6.0]), part([0.0, 0.0], [4.0, 2.0]), part([5.0, 5.0], [9.0, 7.0])];
        let found = in_rows(&parts, &sheet(10.0, 10.0), &plain());
        assert_eq!(tos(&found), [([0.0, 0.0], 0), ([4.0, 0.0], 0), ([0.0, 3.0], 0)]);
        assert!(found.laid.iter().all(|l| l.whole));
        assert!(found.copies.is_empty() && !found.over);
        // With a gap of 1 between parts and a border of 0.5.
        let set = Settings { border: 0.5, clear: 1.0, ..plain() };
        assert_eq!(tos(&in_rows(&parts, &sheet(10.0, 10.0), &set)), [([0.5, 0.5], 0), ([5.5, 0.5], 0), ([0.5, 4.5], 0)]);
    }

    #[test]
    fn rows_run_from_the_chosen_corner_and_along_the_chosen_side() {
        let parts = [part([0.0, 0.0], [4.0, 3.0]), part([0.0, 0.0], [4.0, 2.0]), part([0.0, 0.0], [4.0, 2.0])];
        let set = Settings { from_right: true, from_top: true, ..plain() };
        assert_eq!(tos(&in_rows(&parts, &sheet(10.0, 10.0), &set)), [([6.0, 7.0], 0), ([2.0, 8.0], 0), ([6.0, 5.0], 0)]);
        // Up the sheet: the three don't fit in a height of 6, so the third starts the next column.
        let set = Settings { along_x: false, ..plain() };
        assert_eq!(tos(&in_rows(&parts, &sheet(10.0, 6.0), &set)), [([0.0, 0.0], 0), ([0.0, 3.0], 0), ([4.0, 0.0], 0)]);
    }

    #[test]
    fn rows_go_on_to_a_new_sheet_and_say_when_they_run_past() {
        let parts = [part([0.0, 0.0], [6.0, 6.0]), part([0.0, 0.0], [6.0, 6.0])];
        let found = in_rows(&parts, &sheet(10.0, 10.0), &plain());
        assert_eq!(tos(&found), [([0.0, 0.0], 0), ([0.0, 0.0], 1)]);
        assert!(!found.over);
        // A part taller than the sheet is laid all the same, and doesn't count as placed.
        let found = in_rows(&[part([0.0, 0.0], [4.0, 12.0])], &sheet(10.0, 10.0), &plain());
        assert_eq!(tos(&found), [([0.0, 0.0], 0)]);
        assert!(found.over && !found.laid[0].whole);
    }

    #[test]
    fn rows_go_around_what_is_on_the_sheet() {
        let there = Sheet { w: 10.0, h: 10.0, there: vec![boxed([0.0, 0.0], [4.0, 4.0])] };
        let set = Settings { clear: 1.0, ..plain() };
        let found = in_rows(&[part([0.0, 0.0], [3.0, 3.0]), part([0.0, 0.0], [7.0, 2.0])], &there, &set);
        assert_eq!(tos(&found), [([5.0, 0.0], 0), ([0.0, 5.0], 0)]);
    }

    #[test]
    fn copies_fill_the_room_left_in_the_rows() {
        let parts = [BoxPart { lo: [2.0, 2.0], hi: [7.0, 7.0], fills: true }];
        let found = in_rows(&parts, &sheet(10.0, 10.0), &plain());
        assert_eq!(tos(&found), [([0.0, 0.0], 0)]);
        let copies: Vec<(usize, P, usize)> = found.copies.iter().map(|c| (c.part, c.to, c.sheet)).collect();
        assert_eq!(copies, [(0, [5.0, 0.0], 0), (0, [0.0, 5.0], 0), (0, [5.0, 5.0], 0)]);
    }

    #[test]
    fn a_part_turns_to_the_shallowest_row_that_fits() {
        let bar = |w: f64, h: f64| vec![[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]];
        let set = Settings { turn_step: 90.0, ..plain() };
        // Standing, it lies down for a shallower row; lying, it stays.
        assert_eq!(row_turn(&bar(10.0, 30.0), [5.0, 15.0], &sheet(100.0, 100.0), &set), Some(90.0));
        assert_eq!(row_turn(&bar(30.0, 10.0), [15.0, 5.0], &sheet(100.0, 100.0), &set), None);
        // Too long to lie across the sheet, it stands.
        assert_eq!(row_turn(&bar(30.0, 10.0), [15.0, 5.0], &sheet(20.0, 100.0), &set), Some(90.0));
        // No turning: it stays as it lies.
        assert_eq!(row_turn(&bar(10.0, 30.0), [5.0, 15.0], &sheet(100.0, 100.0), &plain()), None);
    }

    #[test]
    fn the_holes_of_a_part_are_its_outlines_smaller_than_the_biggest() {
        let (outer, hole) = (boxed([0.0, 0.0], [10.0, 10.0]), boxed([2.0, 2.0], [8.0, 8.0]));
        assert_eq!(holes_among(vec![hole.clone(), outer.clone()]), vec![hole]);
        assert!(holes_among(vec![outer]).is_empty());
        assert!(holes_among(Vec::new()).is_empty());
    }

    #[test]
    fn a_small_part_goes_into_the_hole_of_a_bigger_one() {
        let parts = [part([20.0, 0.0], [22.0, 2.0]), part([0.0, 0.0], [10.0, 10.0]), part([30.0, 0.0], [37.0, 3.0])];
        let holes = [Vec::new(), vec![boxed([2.0, 2.0], [8.0, 8.0])], Vec::new()];
        let set = Settings { clear: 1.0, ..plain() };
        let found = in_holes(&parts, &holes, &set);
        // The 2 by 2 goes in, the gap from the hole's side; the 7 by 3 has no room there.
        assert_eq!(found.guests, [Guest { part: 0, host: 0, at: [3.0, 3.0] }]);
        assert_eq!(found.order, [1, 2]);
        // What fills the room left stays out of holes.
        let filling = [BoxPart { fills: true, ..parts[0] }, parts[1], parts[2]];
        let found = in_holes(&filling, &holes, &set);
        assert!(found.guests.is_empty());
        assert_eq!(found.order, [1, 2, 0]);
    }

    #[test]
    fn an_outline_is_filled_biggest_first_from_the_corner() {
        let outline = boxed([0.0, 0.0], [10.0, 10.0]);
        let parts = [part([50.0, 50.0], [52.0, 52.0]), part([60.0, 60.0], [63.0, 63.0]), part([0.0, 0.0], [20.0, 2.0])];
        let set = Settings { border: 1.0, ..plain() };
        let found = in_outline(&parts, &outline, &set).unwrap();
        assert_eq!(found, [(2, vec![]), (1, vec![[1.0, 1.0]]), (0, vec![[4.0, 1.0]])]);
        let set = Settings { border: 1.0, from_right: true, from_top: true, along_x: false, ..plain() };
        let found = in_outline(&parts[..2], &outline, &set).unwrap();
        assert_eq!(found, [(1, vec![[6.0, 6.0]]), (0, vec![[7.0, 4.0]])]);
        assert_eq!(in_outline(&parts, &Path::closed(Vec::new()), &set), None);
    }

    #[test]
    fn copies_fill_the_room_left_in_an_outline() {
        let outline = boxed([0.0, 0.0], [10.0, 10.0]);
        let parts = [BoxPart { lo: [0.0, 0.0], hi: [4.0, 4.0], fills: true }];
        let set = Settings { border: 1.0, ..plain() };
        let found = in_outline(&parts, &outline, &set).unwrap();
        assert_eq!(found, [(0, vec![[1.0, 1.0], [5.0, 1.0], [1.0, 5.0], [5.0, 5.0]])]);
    }

    #[test]
    fn parts_nest_by_shape_side_by_side_from_the_corner() {
        // Cells of 0.5: a part takes the cells its material touches, so a 20 by 20 square takes
        // 42 cells each way, and the sheet's first cell, half over its side, is never used.
        let square = |x: f64| Shape { outlines: vec![boxed([x, 40.0], [x + 20.0, 60.0])], may_turn: true, fills: false };
        let found = by_shape(&[square(40.0), square(70.0)], &sheet(100.0, 100.0), None, &plain());
        assert_eq!((found.left_out, found.sheets), (0, 1));
        assert_eq!(found.laid.len(), 2);
        assert_eq!((found.laid[0].part, found.laid[0].centre), (0, [50.0, 50.0]));
        assert_eq!(found.laid[0].places, [ShapePlace { sheet: 0, turn: 0.0, flip: false, shift: [-39.0, -39.0] }]);
        assert_eq!((found.laid[1].part, found.laid[1].centre), (1, [80.0, 50.0]));
        assert_eq!(found.laid[1].places, [ShapePlace { sheet: 0, turn: 0.0, flip: false, shift: [-48.0, -39.0] }]);
    }

    #[test]
    fn by_shape_a_part_turns_to_fit_and_goes_on_a_new_sheet_or_is_left_out() {
        let bar = Shape { outlines: vec![boxed([0.0, 0.0], [30.0, 10.0])], may_turn: true, fills: false };
        let set = Settings { turn_step: 90.0, ..plain() };
        // Too long to lie across a sheet 20 wide: it stands.
        let found = by_shape(std::slice::from_ref(&bar), &sheet(20.0, 100.0), None, &set);
        assert_eq!(found.laid[0].places.iter().map(|p| p.turn).collect::<Vec<_>>(), [90.0]);
        // One that may not turn has no place: none on a new sheet either, so it is left out.
        let fixed = Shape { may_turn: false, ..bar.clone() };
        let found = by_shape(&[fixed], &sheet(20.0, 100.0), None, &set);
        assert_eq!((found.laid.len(), found.left_out, found.sheets), (0, 1, 1));
        // Two that fill the sheet one each: the second starts a new sheet.
        let big = Shape { outlines: vec![boxed([0.0, 0.0], [60.0, 60.0])], may_turn: false, fills: false };
        let found = by_shape(&[big.clone(), big.clone()], &sheet(100.0, 100.0), None, &plain());
        assert_eq!(found.laid.iter().map(|l| l.places[0].sheet).collect::<Vec<_>>(), [0, 1]);
        assert_eq!(found.sheets, 2);
        // In an outline there is no new sheet: the second is left out.
        let outline = boxed([0.0, 0.0], [100.0, 100.0]);
        let found = by_shape(&[big.clone(), big], &sheet(200.0, 200.0), Some(&outline), &plain());
        assert_eq!((found.laid.len(), found.left_out, found.sheets), (1, 1, 1));
        // A part with nothing closed is left alone.
        let found = by_shape(&[Shape::default()], &sheet(100.0, 100.0), None, &plain());
        assert_eq!((found.laid.len(), found.left_out), (0, 0));
    }

    #[test]
    fn by_shape_a_part_goes_into_the_hole_of_another_only_with_part_in_part() {
        let ring =
            Shape { outlines: vec![boxed([0.0, 0.0], [60.0, 60.0]), boxed([10.0, 10.0], [50.0, 50.0])], may_turn: false, fills: false };
        let small = Shape { outlines: vec![boxed([0.0, 0.0], [20.0, 20.0])], may_turn: false, fills: false };
        // Both start at the origin, so each one's shift is where it lands.
        let inside = |found: &ByShape| {
            let s = found.laid[1].places[0].shift;
            let r = found.laid[0].places[0].shift;
            s[0] > r[0] + 10.0 && s[0] + 20.0 < r[0] + 50.0 && s[1] > r[1] + 10.0 && s[1] + 20.0 < r[1] + 50.0
        };
        // No room beside the ring on a sheet 70 wide: in its hole, or else above it.
        let set = Settings { part_in_part: true, ..plain() };
        assert!(inside(&by_shape(&[ring.clone(), small.clone()], &sheet(70.0, 100.0), None, &set)));
        assert!(!inside(&by_shape(&[ring, small], &sheet(70.0, 100.0), None, &plain())));
    }
}
