//! The grid nesting by shape draws the sheet and the parts on, and finding a part its place there.

use super::cells::{cell_centre, cells_free, fill_cells, seg_dist, Place, Rows};
use super::{turned, Settings, Sheet, MOST_FILL};
use crate::geometry::geom::{self, Path, P};

/// How many grid cells nesting by shape lays across the sheet's longer side (Burin's choice, so
/// a nest takes a moment rather than minutes).
const SHAPE_CELLS: f64 = 200.0;

/// One way a part may lie: how it is turned and whether it is mirrored, and the cells its
/// material touches as runs (row, first cell, past the last) from its own corner `origin`.
pub(super) struct Way {
    pub(super) turn: f64,
    pub(super) flip: bool,
    pub(super) origin: P,
    pw: usize,
    ph: usize,
    runs: Vec<(usize, usize, usize)>,
}

/// The grid nesting by shape draws on: cells over the sheet, or over the box of the outline
/// chosen, about 200 across.
pub(super) struct ShapeGrid {
    /// Where the grid starts, on the sheet.
    pub(super) lo: P,
    pub(super) cell: f64,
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
    pub(super) fn new(sheet: &Sheet, outline: Option<&Path>, set: &Settings) -> ShapeGrid {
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
    pub(super) fn blank(&self, outline: Option<&Path>) -> Rows {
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
    pub(super) fn claim_existing(&self, rows: &mut [Vec<u64>], there: &[Path], clear: f64) {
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
    pub(super) fn ways(&self, paths: &[Path], centre: P, turns: &[f64], flips: &[bool], part_in_part: bool) -> Vec<Way> {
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
    pub(super) fn first_spot(&self, sheets: &mut Vec<Rows>, ways: &[Way], may_add: bool) -> Option<Place> {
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
    pub(super) fn take_places(&self, sheets: &mut [Rows], ways: &[Way], first: Place, fills: bool, copied: &mut usize) -> Vec<Place> {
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

/// Takes the cells a way of lying needs, at a place.
fn take_cells(sheets: &mut [Rows], ways: &[Way], (si, (w, ox, oy)): Place) {
    for (y, a, b) in &ways[w].runs {
        fill_cells(&mut sheets[si], oy + y, ox + a, ox + b);
    }
}
