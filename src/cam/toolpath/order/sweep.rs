//! Sweeps across the job: shapes placed, sorted into cells of their typical size, and taken row by row.

use super::*;

/// Grid cells are this many times the size of a typical shape.
const CELL_SIZE: f64 = 1.5;
/// Shapes left out at each end when working out that typical size, so odd ones don't count.
const SIZE_TRIM: f64 = 0.1;
/// The most columns, and the most rows, of cells.
const MOST_CELLS: usize = 200;
/// A typical shape smaller than this, in the job's unit, has no size at all: cells can't be sized from it.
const SMALLEST_SIZE: f64 = 1e-8;
/// How many columns and rows of cells there are then.
const CELLS_WITHOUT_SIZE: usize = 20;
/// Fewer shapes than this all go in one cell.
const FEWEST_FOR_CELLS: usize = 4;
/// How far the cells reach past the shapes all round.
const CELL_MARGIN: f64 = 0.01;

/// The cells shapes are sorted into: how many columns and rows, where the first one starts and the size of one.
struct CellGrid {
    nx: usize,
    ny: usize,
    x0: f64,
    y0: f64,
    cw: f64,
    ch: f64,
}

impl CellGrid {
    /// The shapes of each cell, each shape in the cell its start is in.
    fn filled(&self, items: &[Placed], level: &[usize], route: &[usize]) -> Vec<Vec<usize>> {
        let CellGrid { nx, ny, x0, y0, cw, ch } = *self;
        let mut rank = vec![0; nx * ny];
        for (k, c) in route.iter().enumerate() {
            rank[*c] = k;
        }
        let mut cells: Vec<Vec<usize>> = vec![Vec::new(); nx * ny];
        for i in level {
            let s = items[*i].start;
            let col = (((s[0] - x0) / cw) as usize).min(nx - 1);
            let row = (((s[1] - y0) / ch) as usize).min(ny - 1);
            // On the line between cells it goes in the first of them along the route.
            let mut cell = route[0];
            let mut best = usize::MAX;
            for r in row.saturating_sub(1)..=(row + 1).min(ny - 1) {
                for c in col.saturating_sub(1)..=(col + 1).min(nx - 1) {
                    let holds = x0 + c as f64 * cw <= s[0]
                        && s[0] <= x0 + (c + 1) as f64 * cw
                        && y0 + r as f64 * ch <= s[1]
                        && s[1] <= y0 + (r + 1) as f64 * ch;
                    if holds && rank[r * nx + c] < best {
                        best = rank[r * nx + c];
                        cell = r * nx + c;
                    }
                }
            }
            cells[cell].push(*i);
        }
        cells
    }
}

pub(in crate::cam::toolpath) fn placed(item: &(Vec<P>, bool)) -> Placed {
    let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
    for p in &item.0 {
        for k in 0..2 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    Placed { start: item.0[0], end: end_of(item), lo, hi }
}

/// How many columns and rows of cells to sort shapes into.
pub(in crate::cam::toolpath) fn cell_counts(items: &[Placed], level: &[usize], width: f64, height: f64) -> (usize, usize) {
    if level.len() < FEWEST_FOR_CELLS {
        return (1, 1);
    }
    let w = typical_size(level.iter().map(|i| items[*i].hi[0] - items[*i].lo[0]).collect());
    let h = typical_size(level.iter().map(|i| items[*i].hi[1] - items[*i].lo[1]).collect());
    if w < SMALLEST_SIZE || h < SMALLEST_SIZE {
        return (CELLS_WITHOUT_SIZE, CELLS_WITHOUT_SIZE);
    }
    let count = |whole: f64, one: f64| ((whole / (CELL_SIZE * one) + 0.5) as usize).clamp(1, MOST_CELLS);
    (count(width, w), count(height, h))
}

fn typical_size(mut sizes: Vec<f64>) -> f64 {
    sizes.sort_by(f64::total_cmp);
    let n = sizes.len();
    let (from, to) = (((n as f64 * SIZE_TRIM) as usize), n - (n as f64 * SIZE_TRIM) as usize);
    let kept = &sizes[from..to.max(from + 1).min(n)];
    kept.iter().sum::<f64>() / kept.len().max(1) as f64
}

pub(in crate::cam::toolpath) fn swept(items: &[Placed], level: &[usize], sweep: Sweep, from: P) -> Vec<usize> {
    let (mut lo, mut hi) = (from, from);
    for i in level {
        for k in 0..2 {
            lo[k] = lo[k].min(items[*i].lo[k]);
            hi[k] = hi[k].max(items[*i].hi[k]);
        }
    }
    let (width, height) = (hi[0] - lo[0], hi[1] - lo[1]);
    let (nx, ny) = cell_counts(items, level, width, height);
    let mut route = cell_route(nx, ny, sweep);
    let grid = CellGrid {
        nx,
        ny,
        x0: lo[0] - CELL_MARGIN,
        y0: lo[1] - CELL_MARGIN,
        cw: (width + 2.0 * CELL_MARGIN) / nx as f64,
        ch: (height + 2.0 * CELL_MARGIN) / ny as f64,
    };
    let mut cells = grid.filled(items, level, &route);
    let mut at = from;
    let mut out = Vec::with_capacity(level.len());
    if sweep == Sweep::Grid {
        // Always on to the cell with the nearest shape in it, the earlier one if two are as near.
        route.retain(|c| !cells[*c].is_empty());
        while !route.is_empty() {
            let nearest = |cell: &Vec<usize>| cell.iter().map(|i| gap(items[*i].start, at)).fold(f64::MAX, f64::min);
            let k = (0..route.len()).min_by(|a, b| nearest(&cells[route[*a]]).total_cmp(&nearest(&cells[route[*b]]))).unwrap_or(0);
            let next = route.remove(k);
            empty_cell(items, &mut cells[next], &mut at, &mut out);
        }
    } else {
        for c in route {
            empty_cell(items, &mut cells[c], &mut at, &mut out);
        }
    }
    out
}

/// The cells in the order they're gone through. Each column or row goes the opposite way to the last.
fn cell_route(nx: usize, ny: usize, sweep: Sweep) -> Vec<usize> {
    let mut route: Vec<usize> = Vec::with_capacity(nx * ny);
    if sweep == Sweep::BottomToTop {
        for row in 0..ny {
            for c in 0..nx {
                route.push(row * nx + if row % 2 == 0 { c } else { nx - 1 - c });
            }
        }
    } else {
        for col in 0..nx {
            for r in 0..ny {
                route.push(if col % 2 == 0 { r } else { ny - 1 - r } * nx + col);
            }
        }
    }
    route
}

/// Within a cell, on to the nearest each time.
fn empty_cell(items: &[Placed], cell: &mut Vec<usize>, at: &mut P, out: &mut Vec<usize>) {
    for done in 0..cell.len() {
        let k =
            (done..cell.len()).min_by(|a, b| gap(items[cell[*a]].start, *at).total_cmp(&gap(items[cell[*b]].start, *at))).unwrap_or(done);
        cell.swap(done, k);
        *at = items[cell[done]].end;
        out.push(cell[done]);
    }
    cell.clear();
}

/// How far apart two points are.
fn gap(a: P, b: P) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
