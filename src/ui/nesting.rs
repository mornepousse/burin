//! Nesting: laying the chosen parts out on the sheet, or in an outline, with the least waste.

use crate::app::{App, Datum, LeftForm, Units, Vector, Xform, XformForm};
use crate::edit::Block;
use crate::geom::{self, Path, P};

/// The sheet nesting lays the parts out on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum OnSheet {
    /// The one showing.
    #[default]
    Shown,
    Number(usize),
    New,
}

/// Where nesting lays the parts out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Where {
    pub sheet: OnSheet,
    /// Keeps clear of the shapes that are on the sheet already.
    pub around: bool,
    /// The 3D shapes a part holds, and what's drawn on the other face of it, go along with it.
    pub along: bool,
}

impl Default for Where {
    fn default() -> Self {
        Where { sheet: OnSheet::Shown, around: false, along: true }
    }
}

/// The sheet being filled: its size, and the outlines on it to keep clear of.
struct Space {
    sheet: usize,
    w: f64,
    h: f64,
    there: Vec<Path>,
}

/// What goes along with a part: the 3D shapes over it, and the shapes on the job's other face.
#[derive(Clone, Debug, Default)]
struct Company {
    /// By a part's first shape.
    by_part: std::collections::HashMap<u64, (Vec<usize>, Vec<u64>)>,
}

impl Company {
    fn of(&self, ids: &[u64]) -> (Vec<usize>, Vec<u64>) {
        ids.iter().find_map(|id| self.by_part.get(id)).cloned().unwrap_or_default()
    }
}

/// Room for boxes on a sheet, seen from the corner nesting starts in: along the rows, then across
/// them.
struct Board {
    run: f64,
    depth: f64,
    taken: Vec<(P, P)>,
}

/// The corner of the sheet nesting starts in, from the form's anchor: whether it is a right one,
/// and whether a top one.
fn start_corner(anchor: Datum) -> (bool, bool) {
    match anchor {
        Datum::BottomRight => (true, false),
        Datum::TopLeft => (false, true),
        Datum::TopRight => (true, true),
        _ => (false, false),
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
    fn new(space: &Space, f: &XformForm, border: f64) -> Corner {
        let (right, top) = start_corner(f.anchor);
        Corner { w: space.w, h: space.h, border, right, top, along_x: f.along_x }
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

impl Board {
    fn spot(&self, run: f64, depth: f64, clear: f64) -> Option<P> {
        const HAIR: f64 = 1e-9;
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

/// What a nesting run is told besides the parts: the form, the sheet, the outline to nest in when
/// one was chosen, what fills the room left, and the two gaps.
struct NestJob<'a> {
    f: &'a XformForm,
    space: &'a Space,
    outline: Option<&'a Path>,
    fill: &'a [u64],
    border: f64,
    clear: f64,
}

/// Whether a part is one that fills the room left, the ones in `fill`.
fn fills_room(fill: &[u64], ids: &[u64]) -> bool {
    ids.iter().any(|id| fill.contains(id))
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

/// Takes the cells a way of lying needs, at a place.
fn take_cells(sheets: &mut [Rows], ways: &[Way], (si, (w, ox, oy)): Place) {
    for (y, a, b) in &ways[w].runs {
        fill_cells(&mut sheets[si], oy + y, ox + a, ox + b);
    }
}

/// A point of a part turned about `centre` by the angle whose sine and cosine are `(s, k)`, after
/// being mirrored across `centre` if `flip`.
fn turned(p: P, centre: P, flip: bool, (s, k): (f64, f64)) -> P {
    let x = if flip { centre[0] - (p[0] - centre[0]) } else { p[0] };
    let (dx, dy) = (x - centre[0], p[1] - centre[1]);
    [centre[0] + dx * k - dy * s, centre[1] + dx * s + dy * k]
}

/// The middle of cell (`ix`, `iy`) of a grid of cells `cell` wide that starts at `origin`.
fn cell_centre(origin: P, cell: f64, ix: usize, iy: usize) -> P {
    [origin[0] + (ix as f64 + 0.5) * cell, origin[1] + (iy as f64 + 0.5) * cell]
}

impl ShapeGrid {
    fn new(job: &NestJob) -> ShapeGrid {
        let (jw, jh) = (job.space.w, job.space.h);
        let (area_lo, area_hi) = match job.outline.and_then(|o| geom::bbox(std::slice::from_ref(o))) {
            Some(b) => b,
            None => ([0.0, 0.0], [jw, jh]),
        };
        let span = (area_hi[0] - area_lo[0]).max(area_hi[1] - area_lo[1]);
        let cell = (span / NEST_SHAPE_CELLS).max(1e-4);
        let (nx, ny) = (((area_hi[0] - area_lo[0]) / cell).ceil() as usize + 1, ((area_hi[1] - area_lo[1]) / cell).ceil() as usize + 1);
        let (from_right, from_top) = start_corner(job.f.anchor);
        ShapeGrid {
            lo: area_lo,
            cell,
            nx,
            ny,
            words: nx.div_ceil(64),
            reach: cell * std::f64::consts::FRAC_1_SQRT_2,
            pad: job.clear / 2.0,
            sheet: [jw, jh],
            border: job.border,
            along_x: job.f.along_x,
            from_right,
            from_top,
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

/// The step, between places tried in a box from `lo` to `hi`, at the nester's `resolution`:
/// coarser only for a very big box.
fn search_step(lo: P, hi: P, resolution: f64) -> f64 {
    let cells = ((hi[0] - lo[0]) / resolution) * ((hi[1] - lo[1]) / resolution);
    resolution * (cells / 40_000.0).sqrt().max(1.0)
}

/// The first place in a hole for a box `gw` wide and `gh` high, `clear` from the hole's side and
/// from the boxes already `taken` in it, as the box's bottom left corner.
fn hole_spot(hole: &Path, taken: &[(P, P)], (gw, gh): (f64, f64), clear: f64, resolution: f64) -> Option<P> {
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

/// Puts the tallest parts first (the widest when the rows run up the sheet).
fn sort_tallest_first(sized: &mut [Block], along_x: bool) {
    sized.sort_by(|a, b| {
        let height = |x: &Block| if along_x { x.hi[1] - x.lo[1] } else { x.hi[0] - x.lo[0] };
        height(b).total_cmp(&height(a))
    });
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
struct Laid {
    /// Its bottom left corner on the sheet, and the sheet.
    to: P,
    on: usize,
    /// It fits across the sheet, give or take a hair.
    fits: bool,
    /// It fits across the sheet exactly, so it counts as placed.
    whole: bool,
}

impl Placer {
    fn new(job: &NestJob) -> Placer {
        let corner = Corner::new(job.space, job.f, job.border);
        let there: Vec<(P, P)> =
            job.space.there.iter().filter_map(|p| geom::bbox(std::slice::from_ref(p))).map(|(lo, hi)| corner.on_board(lo, hi)).collect();
        let (w, h) = (job.space.w - 2.0 * job.border, job.space.h - 2.0 * job.border);
        let (primary, secondary) = if job.f.along_x { (w, h) } else { (h, w) };
        Placer {
            boards: vec![corner.board(there.clone())],
            around: !there.is_empty(),
            corner,
            along_x: job.f.along_x,
            primary,
            secondary,
            clear: job.clear,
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

/// What nesting would lay out, as `nest_parts` finds it.
#[derive(Default)]
pub(crate) struct NestParts {
    pub parts: usize,
    pub left_out: usize,
    pub outlines: Vec<Path>,
    pub holes: Vec<Path>,
    /// The outline to nest in, when one was chosen.
    pub sheet: Option<Vec<Path>>,
}

/// The most copies nesting fills the room left with.
const MOST_FILL: usize = 1000;

impl App {
    /// Makes the extra copies the chosen parts ask for (their nesting copies), so they're laid
    /// out with the rest, and adds them to the selection. A piece is copied whole, as a new
    /// piece. The counts go back to one once the copies are made, so nesting again doesn't
    /// multiply them.
    fn make_nest_copies(&mut self, boundary: Option<u64>, company: &mut Company) {
        let items: Vec<Vector> = self.selection_in_click_order().into_iter().filter(|v| Some(v.id) != boundary).collect();
        for b in self.blocks(&items, None) {
            let copies = b.ids.iter().filter_map(|id| self.doc.nest_copies.get(id)).copied().max().unwrap_or(1);
            for id in &b.ids {
                self.doc.nest_copies.remove(id);
            }
            for _ in 1..copies {
                self.copy_part(&b.ids, company);
            }
        }
    }

    /// Copies a part where it is, with what goes along with it, and adds the copy to the selection:
    /// its shapes.
    fn copy_part(&mut self, ids: &[u64], company: &mut Company) -> Vec<u64> {
        let originals: Vec<Vector> = self.doc.vectors.iter().filter(|v| ids.contains(&v.id)).cloned().collect();
        let piece = originals.iter().find_map(|v| v.piece).map(|_| self.doc.new_id());
        let mut made = Vec::new();
        for mut v in originals {
            v.id = self.doc.new_id();
            if v.piece.is_some() {
                v.piece = piece;
            }
            made.push(v.id);
            self.doc.vectors.push(v);
        }
        self.selected.extend(&made);
        let (comps, others) = company.of(ids);
        if let Some(first) = made.first() {
            let mut along: (Vec<usize>, Vec<u64>) = Default::default();
            for c in comps {
                along.0.push(self.doc.components.len());
                self.doc.components.push(self.doc.components[c].clone());
            }
            for mut v in self.doc.vectors.iter().filter(|v| others.contains(&v.id)).cloned().collect::<Vec<_>>() {
                v.id = self.doc.new_id();
                along.1.push(v.id);
                self.doc.vectors.push(v);
            }
            company.by_part.insert(*first, along);
        }
        made
    }

    /// What goes along with each part: the 3D shapes wholly over it, and the shapes wholly over it
    /// on the other face of a two-sided job.
    fn nest_company(&self, parts: &[Block], f: &XformForm) -> Company {
        let mut out = Company::default();
        if !f.nest.along {
            return out;
        }
        // The smallest part that holds a box: a part may lie in another's hole.
        let holder = |lo: P, hi: P| {
            let e = 1e-6 * (hi[0] - lo[0] + hi[1] - lo[1]);
            parts
                .iter()
                .filter(|b| lo[0] >= b.lo[0] - e && lo[1] >= b.lo[1] - e && hi[0] <= b.hi[0] + e && hi[1] <= b.hi[1] + e)
                .min_by(|a, b| {
                    let area = |x: &Block| (x.hi[0] - x.lo[0]) * (x.hi[1] - x.lo[1]);
                    area(a).total_cmp(&area(b))
                })
                .and_then(|b| b.ids.first().copied())
        };
        for (i, c) in self.doc.components.iter().enumerate().filter(|(_, c)| !c.whole) {
            if let Some(id) = geom::bbox(&c.paths).and_then(|(lo, hi)| holder(lo, hi)) {
                out.by_part.entry(id).or_default().0.push(i);
            }
        }
        if self.doc.job.two_sided {
            let chosen: Vec<u64> = parts.iter().flat_map(|b| b.ids.iter().copied()).collect();
            let other = |v: &&Vector| v.sheet == self.doc.active_sheet && v.face != self.doc.active_face && !chosen.contains(&v.id);
            for v in self.doc.vectors.iter().filter(other) {
                let Some((lo, hi)) = geom::bbox(&v.paths) else { continue };
                let (a, b) = (self.through(lo), self.through(hi));
                let (lo, hi) = ([a[0].min(b[0]), a[1].min(b[1])], [a[0].max(b[0]), a[1].max(b[1])]);
                if let Some(id) = holder(lo, hi) {
                    out.by_part.entry(id).or_default().1.push(v.id);
                }
            }
        }
        out
    }

    /// Moves a part, and what goes along with it.
    fn shift_part(&mut self, ids: &[u64], company: &Company, dx: f64, dy: f64) {
        self.translate_ids(ids, dx, dy);
        let (comps, others) = company.of(ids);
        for c in comps {
            crate::modeltools::shift_component(&mut self.doc.components[c], [dx, dy]);
            self.model_dirty = true;
        }
        let (ox, oy) = if self.doc.job.flip_around_y { (-dx, dy) } else { (dx, -dy) };
        self.translate_ids(&others, ox, oy);
    }

    /// Turns a part, and what goes along with it.
    fn turn_part(&mut self, ids: &[u64], company: &Company, f: impl Fn(P) -> P) {
        let keep = std::mem::replace(&mut self.selected, ids.to_vec());
        self.map_selected(&f);
        let (comps, others) = company.of(ids);
        for c in comps {
            for p in self.doc.components[c].paths.iter_mut().flat_map(|p| p.pts.iter_mut()) {
                *p = f(*p);
            }
            self.model_dirty = true;
        }
        self.selected = others;
        let (w, h, around_y) = (self.doc.job.width, self.doc.job.height, self.doc.job.flip_around_y);
        let through = move |p: P| if around_y { [w - p[0], p[1]] } else { [p[0], h - p[1]] };
        self.map_selected(|p| through(f(through(p))));
        self.selected = keep;
    }

    /// Whether a part may be turned: not with a 3D shape made from a picture or a model, whose
    /// heights only go straight along the sheet.
    fn may_turn(&self, ids: &[u64], company: &Company) -> bool {
        company.of(ids).0.iter().all(|c| self.doc.components[*c].surface.is_none())
    }

    /// The sheet the form asks to fill, made if it's a new one, and what's on it besides `parts`.
    fn nest_space(&mut self, f: &XformForm, parts: &[u64]) -> Space {
        self.doc.keep_active_job();
        let sheet = match f.nest.sheet {
            OnSheet::Number(k) if k < self.doc.sheet_count() => k,
            OnSheet::New if self.doc.sheet_count() < u8::MAX as usize => {
                self.doc.extra_sheets += 1;
                self.doc.sheet_jobs.push(self.doc.job.clone());
                self.doc.sheet_count() - 1
            }
            _ => self.doc.active_sheet as usize,
        };
        let there = if f.nest.around {
            let mut there = Vec::new();
            for v in &self.doc.vectors {
                let same_face = !self.doc.job.two_sided || v.face == self.doc.active_face;
                if v.sheet as usize == sheet && same_face && !parts.contains(&v.id) && !v.construction {
                    there.extend(v.paths.iter().filter(|p| p.closed && p.pts.len() > 2).cloned());
                }
            }
            there
        } else {
            Vec::new()
        };
        let job = self.doc.sheet_job(sheet);
        Space { sheet, w: job.width, h: job.height, there }
    }

    /// Puts the parts on their sheets: `landed` says each one's, 0 for the sheet being filled and
    /// the others new ones after the job's last.
    fn put_on_sheets(&mut self, landed: &[(Vec<u64>, usize)], space: &Space, company: &Company) {
        let first_new = self.doc.sheet_count();
        let more = landed.iter().map(|l| l.1).max().unwrap_or(0);
        for _ in 0..more {
            if self.doc.sheet_count() < u8::MAX as usize {
                self.doc.extra_sheets += 1;
                self.doc.sheet_jobs.push(self.doc.sheet_job(space.sheet).clone());
            }
        }
        let last = self.doc.sheet_count() - 1;
        for (ids, s) in landed {
            let sheet = if *s == 0 { space.sheet } else { (first_new + s - 1).min(last) };
            let others = company.of(ids).1;
            if sheet != self.doc.active_sheet as usize && !others.is_empty() {
                // The other face of a sheet of another size lies elsewhere.
                let (job, to) = (&self.doc.job, self.doc.sheet_job(sheet));
                let (dx, dy) = if job.flip_around_y { (to.width - job.width, 0.0) } else { (0.0, to.height - job.height) };
                self.translate_ids(&others, dx, dy);
            }
            for v in self.doc.vectors.iter_mut().filter(|v| ids.contains(&v.id) || others.contains(&v.id)) {
                v.sheet = sheet as u8;
            }
        }
        let away: Vec<u64> = landed.iter().filter(|(_, s)| *s > 0).flat_map(|(ids, _)| ids.iter().copied()).collect();
        self.selected.retain(|id| !away.contains(id));
        if space.sheet != self.doc.active_sheet as usize {
            let chosen = std::mem::take(&mut self.selected);
            self.show_sheet(space.sheet);
            let here: Vec<u64> = self.doc.vectors.iter().filter(|v| v.sheet as usize == space.sheet).map(|v| v.id).collect();
            self.selected = chosen.into_iter().filter(|id| here.contains(id)).collect();
        }
        self.dirty = true;
    }

    /// Each part's closed outlines with its area, the parts that fill the room left last and the
    /// biggest first. A part with nothing closed is left out.
    fn shape_items(&self, parts: Vec<Vec<u64>>, fill: &[u64]) -> Vec<(Vec<u64>, Vec<Path>, f64)> {
        let mut items: Vec<(Vec<u64>, Vec<Path>, f64)> = parts
            .into_iter()
            .map(|ids| {
                let paths: Vec<Path> = self
                    .doc
                    .vectors
                    .iter()
                    .filter(|v| ids.contains(&v.id))
                    .flat_map(|v| v.paths.iter().filter(|p| p.closed && p.pts.len() > 2).cloned())
                    .collect();
                let area = geom::bbox(&paths).map_or(0.0, |(l, h)| (h[0] - l[0]) * (h[1] - l[1]));
                (ids, paths, area)
            })
            .filter(|(_, paths, _)| !paths.is_empty())
            .collect();
        // What fills the room left comes last.
        items.sort_by(|a, b| fills_room(fill, &a.0).cmp(&fills_room(fill, &b.0)).then(b.2.total_cmp(&a.2)));
        items
    }

    /// Puts a part down at each of its places, the first for itself and the others for copies of
    /// it, turned and mirrored as its way of lying says. Says where each went: its shapes and its
    /// sheet.
    fn put_by_shape(
        &mut self,
        ids: &[u64],
        places: Vec<Place>,
        ways: &[Way],
        centre: P,
        grid: &ShapeGrid,
        company: &mut Company,
    ) -> Vec<(Vec<u64>, usize)> {
        let mut landed = Vec::new();
        // The copies first, while the part is still as it was.
        for (k, (si, (w, ox, oy))) in places.into_iter().enumerate().rev() {
            let ids = if k > 0 { self.copy_part(ids, company) } else { ids.to_vec() };
            let Way { turn, flip, origin, .. } = &ways[w];
            // Turn and mirror the part as chosen, then move it into place.
            let sc = turn.to_radians().sin_cos();
            let flip = *flip;
            if flip || *turn != 0.0 {
                self.turn_part(&ids, company, |p| turned(p, centre, flip, sc));
            }
            let to = [grid.lo[0] + ox as f64 * grid.cell, grid.lo[1] + oy as f64 * grid.cell];
            self.shift_part(&ids, company, to[0] - origin[0], to[1] - origin[1]);
            landed.push((ids, si));
        }
        landed
    }

    /// Nests by true shape. The sheet (or the chosen outline) and each part are drawn on a grid of
    /// cells, about 200 across the sheet; a part's cells are those its material touches, grown by
    /// half the tool's gap, so two parts never come closer than the gap. Biggest parts first, each
    /// in every allowed turn (and mirrored, if asked) goes to the first free place from the chosen
    /// corner, in rows along the chosen direction; the turn that lands earliest wins. With part in
    /// part, holes stay free for smaller parts; without, a part is filled in. A part with no room
    /// left starts a new sheet (or, in an outline, stays where it was).
    fn nest_by_shape(&mut self, parts: Vec<Vec<u64>>, job: &NestJob, company: &mut Company) {
        let f = job.f;
        let grid = ShapeGrid::new(job);
        let items = self.shape_items(parts, job.fill);
        let step = nest_value(f.nest_step);
        let step = if f.nest_turn && step > 0.0 { step } else { NEST_NO_TURN };
        let turns: Vec<f64> = (0..).map(|k| k as f64 * step).take_while(|a| *a < NEST_NO_TURN - crate::geom::SAME).collect();
        let flips: &[bool] = if f.nest_mirror { &[false, true] } else { &[false] };
        let mut sheets: Vec<Rows> = vec![grid.blank(job.outline)];
        // What's on the sheet already takes its room first.
        if !job.space.there.is_empty() {
            grid.claim_existing(&mut sheets[0], &job.space.there, job.clear);
        }
        let mut landed: Vec<(Vec<u64>, usize)> = Vec::new();
        let (mut placed, mut left, mut copied) = (0, 0, 0);
        for (ids, paths, _) in items {
            // A part with no points takes no room.
            let Some((lo, hi)) = geom::bbox(&paths) else { continue };
            let centre = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
            let (turns, flips): (&[f64], &[bool]) = if self.may_turn(&ids, company) { (&turns, flips) } else { (&[0.0], &[false]) };
            let ways = grid.ways(&paths, centre, turns, flips, f.part_in_part);
            // The first place for it on a sheet; none and it's left out.
            let Some(first) = grid.first_spot(&mut sheets, &ways, job.outline.is_none()) else {
                left += 1;
                continue;
            };
            // Each place it takes: the first for itself, the others for its copies if it fills the room left.
            let places = grid.take_places(&mut sheets, &ways, first, fills_room(job.fill, &ids), &mut copied);
            let put = self.put_by_shape(&ids, places, &ways, centre, &grid, company);
            placed += put.len();
            landed.extend(put);
        }
        self.put_on_sheets(&landed, job.space, company);
        let used = sheets.len();
        self.status = if left > 0 {
            tf!("Nested {placed} parts by shape; {left} didn't fit.")
        } else if used > 1 {
            tf!("Nested {placed} parts by shape on {used} sheets.")
        } else {
            tf!("Nested {placed} parts by shape.")
        };
    }

    /// The nester's resolution, in the job's units.
    fn nest_resolution(&self) -> f64 {
        if self.doc.job.units == Units::Mm {
            NEST_RESOLUTION_MM
        } else {
            NEST_RESOLUTION_MM * INCH_PER_MM
        }
    }

    /// Fills a chosen outline instead of the sheet: biggest parts first, each at the first place
    /// from the chosen corner where its box, kept the border gap from the outline and the tool's
    /// gap from the parts already in, fits wholly inside. Places are tried at the nester's
    /// resolution, coarser only for a very big outline. Parts that don't fit stay where they were.
    fn nest_in_outline(&mut self, mut sized: Vec<Block>, guests: &[(Vec<u64>, usize)], job: &NestJob, company: &mut Company) {
        let (f, fill, border, clear) = (job.f, job.fill, job.border, job.clear);
        let Some(outline) = job.outline else { return };
        let Some((ol, oh)) = geom::bbox(std::slice::from_ref(outline)) else { return };
        let step = search_step(ol, oh, self.nest_resolution());
        let mut by_area: Vec<usize> = (0..sized.len()).collect();
        by_area.sort_by(|a, b| {
            let area = |x: &Block| (x.hi[0] - x.lo[0]) * (x.hi[1] - x.lo[1]);
            let last = |x: &Block| fills_room(fill, &x.ids);
            last(&sized[*a]).cmp(&last(&sized[*b])).then(area(&sized[*b]).total_cmp(&area(&sized[*a])))
        });
        let (from_right, from_top) = start_corner(f.anchor);
        let mut taken: Vec<(P, P)> = Vec::new();
        let (mut placed, mut left) = (0, 0);
        for i in by_area {
            let Block { ids, lo, hi } = std::mem::replace(&mut sized[i], Block { ids: Vec::new(), lo: [0.0; 2], hi: [0.0; 2] });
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
            let filling = fills_room(fill, &ids);
            // Rows along the nesting direction, from the chosen corner; copies that fill the room
            // left go on from where the one before went.
            let (outer_n, inner_n) = if f.along_x { (ny, nx) } else { (nx, ny) };
            let (mut outer, mut inner, mut count) = (0, 0, 0);
            'search: while outer <= outer_n {
                while inner <= inner_n {
                    let p = if f.along_x { at(inner, outer) } else { at(outer, inner) };
                    if fits(p, &taken) {
                        let ids = if count > 0 { self.copy_part(&ids, company) } else { ids.clone() };
                        // A copy starts from where the part was put, with nothing in its holes.
                        let from = if count > 0 { taken[taken.len() - count].0 } else { lo };
                        let (dx, dy) = (p[0] - from[0], p[1] - from[1]);
                        self.shift_part(&ids, company, dx, dy);
                        if count == 0 {
                            for (gids, _) in guests.iter().filter(|(_, h)| *h == i) {
                                self.shift_part(gids, company, dx, dy);
                                placed += 1;
                            }
                        }
                        taken.push((p, [p[0] + bw, p[1] + bh]));
                        placed += 1;
                        count += 1;
                        if !filling || count >= MOST_FILL {
                            break 'search;
                        }
                    }
                    inner += 1;
                }
                inner = 0;
                outer += 1;
            }
            if count == 0 {
                left += 1;
            }
        }
        self.status = if left > 0 {
            tf!("Nested {placed} parts in the outline; {left} didn't fit.")
        } else {
            tf!("Nested {placed} parts in the outline.")
        };
    }

    /// Turns each part, in steps of the form's angle, to the turn that makes its row shallowest
    /// while it still fits across the sheet (the smallest box when no turn fits).
    fn turn_parts_to_nest(&mut self, items: &[Vector], f: &XformForm, space: &Space, company: &Company) {
        let border = nest_value(f.border);
        let (w, h) = (space.w - 2.0 * border, space.h - 2.0 * border);
        let (primary, secondary) = if f.along_x { (w, h) } else { (h, w) };
        // Each part gets the form's step when turning is on and the step is above 0, otherwise a
        // full turn (360), which is no turning.
        let step = nest_value(f.nest_step);
        let step = if step > 0.0 { step } else { NEST_NO_TURN };
        // Turns half a turn apart give the same box, so the first half turn is enough.
        let turns: Vec<f64> =
            (0..).map(|k| k as f64 * step).take_while(|a| *a < (NEST_NO_TURN / 2.0).max(step) - crate::geom::SAME).collect();
        for Block { ids, lo, hi } in self.blocks(items, None) {
            // Open lines are never parts, so they aren't turned either.
            if !self.doc.vectors.iter().filter(|v| ids.contains(&v.id)).any(|v| v.paths.iter().any(|p| p.closed && p.pts.len() > 2)) {
                continue;
            }
            if !self.may_turn(&ids, company) {
                continue;
            }
            let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
            let pts: Vec<P> = self
                .doc
                .vectors
                .iter()
                .filter(|v| ids.contains(&v.id))
                .flat_map(|v| v.paths.iter().flat_map(|p| p.pts.iter().copied()))
                .collect();
            let size = |a: f64| {
                let (s, k) = a.to_radians().sin_cos();
                let (mut l, mut g) = ([f64::MAX; 2], [f64::MIN; 2]);
                for p in &pts {
                    let (x, y) = (p[0] - c[0], p[1] - c[1]);
                    let q = [x * k - y * s, x * s + y * k];
                    l = [l[0].min(q[0]), l[1].min(q[1])];
                    g = [g[0].max(q[0]), g[1].max(q[1])];
                }
                let (bw, bh) = (g[0] - l[0], g[1] - l[1]);
                if f.along_x {
                    (bw, bh)
                } else {
                    (bh, bw)
                }
            };
            let fits = |a: &f64| {
                let (run, depth) = size(*a);
                run <= primary + crate::geom::SAME && depth <= secondary + crate::geom::SAME
            };
            let best =
                turns.iter().copied().filter(fits).min_by(|a, b| size(*a).1.total_cmp(&size(*b).1).then(a.total_cmp(b))).or_else(|| {
                    turns.iter().copied().min_by(|a, b| {
                        let (ra, da) = size(*a);
                        let (rb, db) = size(*b);
                        (ra * da).total_cmp(&(rb * db))
                    })
                });
            let Some(a) = best.filter(|a| a.abs() > crate::geom::SAME) else { continue };
            let (s, k) = a.to_radians().sin_cos();
            self.turn_part(&ids, company, |p| {
                let (x, y) = (p[0] - c[0], p[1] - c[1]);
                [c[0] + x * k - y * s, c[1] + x * s + y * k]
            });
        }
    }

    /// What nesting would lay out, for showing before it's done: each part's outlines and its holes,
    /// and how many chosen shapes hold nothing closed.
    pub(crate) fn nest_parts(&self) -> NestParts {
        let mut out = NestParts::default();
        let LeftForm::Xform(f) = &self.left else { return out };
        if f.kind != Xform::Nest {
            return out;
        }
        let mut items = self.selection_in_click_order();
        if f.into_boundary {
            out.sheet = items.pop().map(|v| v.paths);
        }
        for b in self.blocks(&items, None) {
            let shapes = self.doc.vectors.iter().filter(|v| b.ids.contains(&v.id));
            let closed: Vec<&Path> = shapes.flat_map(|v| v.paths.iter()).filter(|p| p.closed && p.pts.len() > 2).collect();
            if closed.is_empty() {
                out.left_out += 1;
                continue;
            }
            out.parts += 1;
            let boxes: Vec<Option<(P, P)>> = closed.iter().map(|p| geom::bbox(std::slice::from_ref(*p))).collect();
            for (k, p) in closed.iter().enumerate() {
                // Inside an odd number of the others, it's a hole.
                let at = p.pts[0];
                let around = closed.iter().enumerate().filter(|(o, q)| {
                    let near = |(lo, hi): (P, P)| at[0] >= lo[0] && at[0] <= hi[0] && at[1] >= lo[1] && at[1] <= hi[1];
                    *o != k && boxes[*o].is_some_and(near) && geom::inside_even_odd(std::iter::once(**q), at)
                });
                if around.count() % 2 == 1 {
                    out.holes.push((*p).clone());
                } else {
                    out.outlines.push((*p).clone());
                }
            }
        }
        out
    }

    /// With "Last vector is nest boundary", the last shape chosen is the outline to fill: gives its
    /// id and its first closed path. Without the option, there is none. A boundary that can't be
    /// nested in says so in the status and gives `Err`.
    fn nest_boundary(&mut self, f: &XformForm, items: &[Vector]) -> Result<Option<(u64, Path)>, ()> {
        if !f.into_boundary {
            return Ok(None);
        }
        // A boundary with an open line in it is refused (string 1086).
        if items.last().is_some_and(|v| v.paths.iter().any(|p| !p.closed)) {
            self.status = crate::i18n::tr("Invalid boundary for nesting: the boundary contains open lines.").into();
            return Err(());
        }
        match items.last().and_then(|v| v.paths.iter().find(|p| p.closed).cloned().map(|p| (v.id, p))) {
            Some(b) if items.len() > 1 => Ok(Some(b)),
            _ => {
                self.status = crate::i18n::tr("Select the parts, then the closed outline to nest them in, last.").into();
                Err(())
            }
        }
    }

    /// The sheet to nest on: the one showing for an outline chosen to nest in, else the form's.
    fn nest_sheet(&mut self, f: &XformForm, boundary: Option<u64>) -> Space {
        if boundary.is_some() {
            let job = &self.doc.job;
            Space { sheet: self.doc.active_sheet as usize, w: job.width, h: job.height, there: Vec::new() }
        } else {
            let chosen: Vec<Vector> = self.selection_in_click_order();
            let parts: Vec<u64> = self.blocks(&chosen, None).into_iter().flat_map(|b| b.ids).collect();
            self.nest_space(f, &parts)
        }
    }

    /// The shapes to nest, in the order they were chosen, without the outline to nest in, after
    /// the turn each part gets in the rows (when turning is on, and not by shape).
    fn nest_items(&mut self, f: &XformForm, boundary: Option<u64>, space: &Space, company: &Company) -> Vec<Vector> {
        let keep_selection = self.selected.clone();
        self.selected.retain(|id| Some(*id) != boundary);
        let items = self.selection_in_click_order();
        if f.nest_turn && !f.by_shape {
            self.turn_parts_to_nest(&items, f, space, company);
        }
        let items = self.selection_in_click_order();
        self.selected = keep_selection;
        items
    }

    /// The parts of these shapes. Only closed outlines make parts (a contour that is closed and
    /// not empty); open lines stay where they are.
    fn nest_blocks(&self, items: &[Vector]) -> Vec<Block> {
        let mut sized = self.blocks(items, None);
        sized.retain(|b| {
            self.doc.vectors.iter().filter(|v| b.ids.contains(&v.id)).any(|v| v.paths.iter().any(|p| p.closed && p.pts.len() > 2))
        });
        sized
    }

    /// The closed outlines of a part inside its biggest: its holes.
    fn holes_of(&self, ids: &[u64]) -> Vec<Path> {
        let paths: Vec<Path> =
            self.doc.vectors.iter().filter(|v| ids.contains(&v.id)).flat_map(|v| v.paths.iter().filter(|p| p.closed).cloned()).collect();
        let size = |p: &Path| geom::bbox(std::slice::from_ref(p)).map_or(0.0, |(l, h)| (h[0] - l[0]) * (h[1] - l[1]));
        let Some(outer) = paths.iter().map(size).fold(None, |m: Option<f64>, s| Some(m.map_or(s, |m| m.max(s)))) else {
            return Vec::new();
        };
        paths.into_iter().filter(|p| size(p) < outer).collect()
    }

    /// Part in part: smaller parts go into the holes of bigger ones first, where they stay as
    /// their host moves. Gives the parts left to lay out, tallest first, and the guests, each
    /// with the place of its host among them.
    fn nest_guests(&mut self, mut sized: Vec<Block>, job: &NestJob, company: &Company) -> (Vec<Block>, Vec<(Vec<u64>, usize)>) {
        let (f, clear) = (job.f, job.clear);
        let mut guests: Vec<(Vec<u64>, usize)> = Vec::new();
        sized.sort_by(|a, b| {
            let area = |x: &Block| (x.hi[0] - x.lo[0]) * (x.hi[1] - x.lo[1]);
            area(b).total_cmp(&area(a))
        });
        let hole_lists: Vec<Vec<Path>> = sized.iter().map(|b| self.holes_of(&b.ids)).collect();
        let mut taken: Vec<Vec<(P, P)>> = vec![Vec::new(); sized.len()];
        let mut is_guest = vec![false; sized.len()];
        // The nester works at a resolution of 0.5 mm; positions in a hole are tried that far apart, coarser only for a
        // very big hole.
        let resolution = self.nest_resolution();
        for g in 1..sized.len() {
            // What fills the room left has nothing to do in a hole.
            if fills_room(job.fill, &sized[g].ids) {
                continue;
            }
            let (glo, ghi) = (sized[g].lo, sized[g].hi);
            let size = (ghi[0] - glo[0], ghi[1] - glo[1]);
            let spot = (0..g)
                .filter(|h| !is_guest[*h])
                .find_map(|h| hole_lists[h].iter().find_map(|hole| hole_spot(hole, &taken[h], size, clear, resolution)).map(|at| (h, at)));
            if let Some((h, [x, y])) = spot {
                let ids = sized[g].ids.clone();
                self.shift_part(&ids, company, x - glo[0], y - glo[1]);
                taken[h].push(([x, y], [x + size.0, y + size.1]));
                is_guest[g] = true;
                guests.push((ids, h));
            }
        }
        // The hosts keep their place in the order; guests leave it.
        let host_ids: Vec<Vec<u64>> = sized.iter().map(|b| b.ids.clone()).collect();
        let mut kept = Vec::new();
        for (i, b) in sized.into_iter().enumerate() {
            if !is_guest[i] {
                kept.push(b);
            }
        }
        sized = kept;
        sort_tallest_first(&mut sized, f.along_x);
        // Guests named by their host's shapes, to follow it.
        for (_, h) in guests.iter_mut() {
            let host = &host_ids[*h];
            *h = sized.iter().position(|b| b.ids == *host).unwrap_or(usize::MAX);
        }
        (sized, guests)
    }

    /// The room left on the sheets, filled with copies of the parts that ask for it. Says how many
    /// copies were made.
    fn fill_room_left(
        &mut self,
        filler: Vec<(Vec<u64>, P, P)>,
        placer: &mut Placer,
        company: &mut Company,
        landed: &mut Vec<(Vec<u64>, usize)>,
    ) -> usize {
        let mut copied = 0;
        for (ids, at, size) in filler {
            for (on, board) in placer.boards.iter_mut().enumerate() {
                while copied < MOST_FILL {
                    let Some(to) = placer.corner.take(board, size, placer.clear) else { break };
                    let copy = self.copy_part(&ids, company);
                    self.shift_part(&copy, company, to[0] - at[0], to[1] - at[1]);
                    landed.push((copy, on));
                    copied += 1;
                }
            }
        }
        copied
    }

    /// Lays the parts out in rows from the chosen corner, around what's on the sheet already.
    /// Those with no room go on new sheets, which are made once all are placed.
    fn nest_in_rows(&mut self, sized: Vec<Block>, guests: &[(Vec<u64>, usize)], job: &NestJob, company: &mut Company) {
        let mut placer = Placer::new(job);
        let mut placed = 0;
        let mut landed: Vec<(Vec<u64>, usize)> = Vec::new();
        let mut filler: Vec<(Vec<u64>, P, P)> = Vec::new();
        for (bi, Block { ids, lo, hi }) in sized.into_iter().enumerate() {
            let size = [hi[0] - lo[0], hi[1] - lo[1]];
            let laid = placer.lay(size);
            let (dx, dy) = (laid.to[0] - lo[0], laid.to[1] - lo[1]);
            self.shift_part(&ids, company, dx, dy);
            if laid.whole {
                placed += 1;
            }
            // The parts in its holes come along, onto its sheet.
            for (gids, _) in guests.iter().filter(|(_, h)| *h == bi) {
                self.shift_part(gids, company, dx, dy);
                placed += 1;
                landed.push((gids.clone(), laid.on));
            }
            if fills_room(job.fill, &ids) && laid.fits {
                filler.push((ids.clone(), laid.to, size));
            }
            landed.push((ids, laid.on));
        }
        placed += self.fill_room_left(filler, &mut placer, company, &mut landed);
        let sheets = landed.iter().map(|l| l.1).max().unwrap_or(0) + 1;
        self.put_on_sheets(&landed, job.space, company);
        self.status = if sheets > 1 {
            tf!("Nested {placed} parts on {sheets} sheets.")
        } else if placer.over() {
            tf!("Nested {placed} parts, but they run past the sheet.")
        } else {
            tf!("Nested {placed} parts.")
        };
    }

    /// Lays the selected parts out in rows from the chosen corner. Parts that don't fit go onto
    /// new sheets after the others, laid out the same way: a sheet is
    /// offered to the nester up to 999 times, then each part moves to the sheet it landed on and
    /// the sheets that are needed are made.
    pub(crate) fn nest_selected(&mut self, f: &XformForm) {
        let items = self.selection_in_click_order();
        if items.is_empty() {
            return;
        }
        let Ok(boundary) = self.nest_boundary(f, &items) else { return };
        self.checkpoint();
        let bid = boundary.as_ref().map(|b| b.0);
        // What fills the room left; asked for once.
        let fill: Vec<u64> = self.selected.iter().copied().filter(|id| self.doc.nest_fill.remove(id) && Some(*id) != bid).collect();
        let parts: Vec<Vector> = items.into_iter().filter(|v| Some(v.id) != bid).collect();
        if !parts.iter().any(|v| v.paths.iter().any(|p| p.closed && p.pts.len() > 2)) {
            self.status = crate::i18n::tr("No suitable parts to nest are selected").into();
            return;
        }
        let mut company = self.nest_company(&self.blocks(&parts, None), f);
        self.make_nest_copies(bid, &mut company);
        // An outline chosen to nest in is on the sheet showing.
        let space = self.nest_sheet(f, bid);
        let items = self.nest_items(f, bid, &space, &company);
        let nv = nest_value;
        let (border, clear) = (nv(f.border), nv(f.tool_dia) + nv(f.clearance));
        let mut sized = self.nest_blocks(&items);
        if sized.is_empty() {
            self.status = crate::i18n::tr("No suitable parts to nest are selected").into();
            return;
        }
        let job = NestJob { f, space: &space, outline: boundary.as_ref().map(|b| &b.1), fill: &fill, border, clear };
        if f.by_shape {
            let parts: Vec<Vec<u64>> = sized.into_iter().map(|b| b.ids).collect();
            self.nest_by_shape(parts, &job, &mut company);
            return;
        }
        sort_tallest_first(&mut sized, f.along_x);
        let mut guests: Vec<(Vec<u64>, usize)> = Vec::new();
        if f.part_in_part {
            (sized, guests) = self.nest_guests(sized, &job, &company);
        }
        if job.outline.is_some() {
            self.nest_in_outline(sized, &guests, &job, &mut company);
            return;
        }
        self.nest_in_rows(sized, &guests, &job, &mut company);
    }
}

impl App {
    /// The parts nesting would lay out, and their holes, while its form is open.
    pub(crate) fn paint_nest_parts(&self, painter: &egui::Painter) {
        let found = self.nest_parts();
        let draw = |paths: &[Path], colour: egui::Color32| {
            for p in paths {
                let mut line: Vec<egui::Pos2> = p.pts.iter().map(|q| self.to_screen(*q)).collect();
                line.push(line[0]);
                painter.add(egui::Shape::line(line, egui::Stroke::new(2.5, colour)));
            }
        };
        draw(&found.outlines, crate::theme::ACCENT);
        draw(&found.holes, crate::theme::NEST_HOLE);
        for p in found.sheet.iter().flatten().filter(|p| p.pts.len() > 1) {
            let mut line: Vec<egui::Pos2> = p.pts.iter().map(|q| self.to_screen(*q)).collect();
            line.push(line[0]);
            let stroke = egui::Stroke::new(2.5, crate::theme::MUTED());
            painter.extend(crate::canvas::dashed_within(&line, stroke, 8.0, 5.0, painter.clip_rect()));
        }
    }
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

/// The nester's resolution at first, in millimetres, and its inches per millimetre.
pub const NEST_RESOLUTION_MM: f64 = 0.5;
pub const INCH_PER_MM: f64 = 0.03937007874;

/// A nesting setting as the form reads it back: anything at or below 0 becomes 0.
pub fn nest_value(v: f64) -> f64 {
    if v > 0.0 {
        v
    } else {
        0.0
    }
}

/// The turn step the nest form starts with, 45 degrees, with turning and part in part ticked,
/// before the saved values are read.
pub const NEST_FORM_STEP: f64 = 45.0;
/// How many grid cells nesting by shape lays across the sheet's longer side (Burin's choice, so
/// a nest takes a moment rather than minutes).
pub const NEST_SHAPE_CELLS: f64 = 200.0;

/// The step a part gets when it may not turn: a full turn.
pub const NEST_NO_TURN: f64 = 360.0;
