//! The order shapes are cut in: nearest first, sweeps across the job, inner shapes before the ones that hold them.

use super::*;

/// Past this many, working out a better way would take longer than it is worth.
const MOST_SHAPES_TO_UNCROSS: usize = 3000;

/// How many of the nearest spots each one tries joining up with.
const TOUR_NEIGHBOURS: usize = 8;
/// The most any stretch moves when the way round is shaken up.
const TOUR_SHAKE: usize = 50;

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

/// Travels this close, as a share, count as the same.
const TIE_SHARE: f64 = 1e-7;

/// What the way of ordering needs to know about a shape.
#[derive(Clone, Copy)]
pub(super) struct Placed {
    pub(super) start: P,
    pub(super) end: P,
    pub(super) lo: P,
    pub(super) hi: P,
}

/// The three ways that sweep over cells of shapes.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Sweep {
    /// Column by column.
    LeftToRight,
    /// Row by row.
    BottomToTop,
    /// Always on to the nearest cell with something in it.
    Grid,
}

pub(super) fn oriented(mut pts: Vec<P>, ccw: bool) -> Vec<P> {
    if (signed_area(&pts) > 0.0) != ccw {
        pts.reverse();
    }
    pts
}

/// Where a shape's cut ends: back at its start if it is closed.
pub(super) fn end_of(item: &(Vec<P>, bool)) -> P {
    if item.1 {
        item.0[0]
    } else {
        item.0[item.0.len() - 1]
    }
}

/// A short way round: always on to the nearest, then undoing wherever the way crosses itself.
pub(super) fn shortest_way(items: Vec<(Vec<P>, bool)>, from: P) -> Vec<(Vec<P>, bool)> {
    let ends: Vec<(P, P)> = items.iter().map(|item| (item.0[0], end_of(item))).collect();
    let order = shortest_order(&ends, from);
    let mut slots: Vec<Option<(Vec<P>, bool)>> = items.into_iter().map(Some).collect();
    order.into_iter().filter_map(|i| slots[i].take()).collect()
}

/// The Shortest Path way: a closed loop through the tool's position and every spot, shortened as far
/// as it will go, then started from the tool.
pub(super) fn shortest_tour(spots: &[P], from: P) -> Vec<usize> {
    let n = spots.len();
    if n < 3 {
        return (0..n).collect();
    }
    let at = |k: usize| if k == 0 { from } else { spots[k - 1] };
    let gap = |a: usize, b: usize| (at(a)[0] - at(b)[0]).hypot(at(a)[1] - at(b)[1]);
    let m = n + 1;
    let mut order: Vec<usize> = Vec::with_capacity(m);
    order.push(0);
    let mut left: Vec<usize> = (1..m).collect();
    while !left.is_empty() {
        let last = order[order.len() - 1];
        let k = (0..left.len()).min_by(|a, b| gap(last, left[*a]).total_cmp(&gap(last, left[*b]))).unwrap_or(0);
        order.push(left.swap_remove(k));
    }
    if n <= MOST_SHAPES_TO_UNCROSS {
        let mut place = vec![0; m];
        for (k, o) in order.iter().enumerate() {
            place[*o] = k;
        }
        let near: Vec<Vec<usize>> = (0..m)
            .map(|a| {
                let mut others: Vec<usize> = (0..m).filter(|o| *o != a).collect();
                let keep = TOUR_NEIGHBOURS.min(others.len());
                if keep < others.len() {
                    others.select_nth_unstable_by(keep, |x, y| gap(a, *x).total_cmp(&gap(a, *y)));
                    others.truncate(keep);
                }
                others.sort_by(|x, y| gap(a, *x).total_cmp(&gap(a, *y)));
                others
            })
            .collect();
        uncross(&mut order, &mut place, &near, &gap, (0..m).collect());
        // Shake up a stretch by swapping two runs of spots, and keep it if that ends up shorter.
        let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut roll = |below: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % below
        };
        if m >= 8 {
            let (mut kept_order, mut kept_place) = (order.clone(), place.clone());
            for _ in 0..m / 10 {
                let most = TOUR_SHAKE.min((m - 2) / 2);
                let (p, one, two) = (roll(m), 1 + roll(most), 1 + roll(most));
                let cell = |k: usize| (p + k) % m;
                let (before, a0, a1, b0, b1, after) = (
                    order[cell(0)],
                    order[cell(1)],
                    order[cell(one)],
                    order[cell(one + 1)],
                    order[cell(one + two)],
                    order[cell(one + two + 1)],
                );
                let added = gap(before, b0) + gap(b1, a0) + gap(a1, after) - gap(before, a0) - gap(a1, b0) - gap(b1, after);
                let first: Vec<usize> = (1..=one).map(|k| order[cell(k)]).collect();
                let second: Vec<usize> = (one + 1..=one + two).map(|k| order[cell(k)]).collect();
                for (k, o) in second.iter().chain(&first).enumerate() {
                    order[cell(k + 1)] = *o;
                    place[*o] = cell(k + 1);
                }
                let saved = uncross(&mut order, &mut place, &near, &gap, vec![before, a0, a1, b0, b1, after]);
                if added - saved < -1e-9 {
                    kept_order.copy_from_slice(&order);
                    kept_place.copy_from_slice(&place);
                } else {
                    order.copy_from_slice(&kept_order);
                    place.copy_from_slice(&kept_place);
                }
            }
        }
    }
    let start = order.iter().position(|o| *o == 0).unwrap_or(0);
    (1..m).map(|k| order[(start + k) % m] - 1).collect()
}

pub(super) fn placed(item: &(Vec<P>, bool)) -> Placed {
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
pub(super) fn cell_counts(items: &[Placed], level: &[usize], width: f64, height: f64) -> (usize, usize) {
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

pub(super) fn swept(items: &[Placed], level: &[usize], sweep: Sweep, from: P) -> Vec<usize> {
    let (mut lo, mut hi) = (from, from);
    for i in level {
        for k in 0..2 {
            lo[k] = lo[k].min(items[*i].lo[k]);
            hi[k] = hi[k].max(items[*i].hi[k]);
        }
    }
    let (width, height) = (hi[0] - lo[0], hi[1] - lo[1]);
    let (nx, ny) = cell_counts(items, level, width, height);
    // The cells in the order they're gone through. Each column or row goes the opposite way to the last.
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
    let mut rank = vec![0; nx * ny];
    for (k, c) in route.iter().enumerate() {
        rank[*c] = k;
    }
    let (x0, y0) = (lo[0] - CELL_MARGIN, lo[1] - CELL_MARGIN);
    let (cw, ch) = ((width + 2.0 * CELL_MARGIN) / nx as f64, (height + 2.0 * CELL_MARGIN) / ny as f64);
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
    let gap = |a: P, b: P| (a[0] - b[0]).hypot(a[1] - b[1]);
    let mut at = from;
    let mut out = Vec::with_capacity(level.len());
    // Within a cell, on to the nearest each time.
    let empty_cell = |cell: &mut Vec<usize>, at: &mut P, out: &mut Vec<usize>| {
        for done in 0..cell.len() {
            let k = (done..cell.len())
                .min_by(|a, b| gap(items[cell[*a]].start, *at).total_cmp(&gap(items[cell[*b]].start, *at)))
                .unwrap_or(done);
            cell.swap(done, k);
            *at = items[cell[done]].end;
            out.push(cell[done]);
        }
        cell.clear();
    };
    if sweep == Sweep::Grid {
        // Always on to the cell with the nearest shape in it, the earlier one if two are as near.
        route.retain(|c| !cells[*c].is_empty());
        while !route.is_empty() {
            let nearest = |cell: &Vec<usize>| cell.iter().map(|i| gap(items[*i].start, at)).fold(f64::MAX, f64::min);
            let k = (0..route.len()).min_by(|a, b| nearest(&cells[route[*a]]).total_cmp(&nearest(&cells[route[*b]]))).unwrap_or(0);
            let next = route.remove(k);
            empty_cell(&mut cells[next], &mut at, &mut out);
        }
    } else {
        for c in route {
            empty_cell(&mut cells[c], &mut at, &mut out);
        }
    }
    out
}

/// Tries the ticked ways of ordering these shapes and keeps the one with the least travel, there and
/// back. With none ticked, left to right, bottom to top and grid are what's tried.
pub(super) fn order_level(items: &[Placed], level: &[usize], choices: OrderChoices, from: P) -> Vec<usize> {
    let none = !(choices.selection || choices.left_to_right || choices.bottom_to_top || choices.grid || choices.shortest);
    let mut tries: Vec<Vec<usize>> = Vec::new();
    if choices.selection {
        tries.push(level.to_vec());
    }
    if choices.left_to_right || none {
        tries.push(swept(items, level, Sweep::LeftToRight, from));
    }
    if choices.bottom_to_top || none {
        tries.push(swept(items, level, Sweep::BottomToTop, from));
    }
    if choices.grid || none {
        tries.push(swept(items, level, Sweep::Grid, from));
    }
    if choices.shortest {
        let spots: Vec<P> =
            level.iter().map(|i| [(items[*i].start[0] + items[*i].end[0]) / 2.0, (items[*i].start[1] + items[*i].end[1]) / 2.0]).collect();
        tries.push(shortest_tour(&spots, from).into_iter().map(|k| level[k]).collect());
    }
    let cost = |list: &[usize]| {
        let (mut at, mut sum) = (from, 0.0);
        for i in list {
            sum += (items[*i].start[0] - at[0]).hypot(items[*i].start[1] - at[1]);
            at = items[*i].end;
        }
        // The way back to the start counts as well.
        sum + (from[0] - at[0]).hypot(from[1] - at[1])
    };
    let first_leg = |list: &[usize]| list.first().map_or(0.0, |i| (items[*i].start[0] - from[0]).hypot(items[*i].start[1] - from[1]));
    let mut best = tries.remove(0);
    for t in tries {
        let (a, b) = (cost(&t), cost(&best));
        // The first is kept on a tie, but the sums come from points kept as
        // 32-bit floats, so ways that go round the same loop either way tie only within rounding, and
        // which one wins is then down to rounding. Saved jobs show it starting nearest the tool.
        let tied = (a - b).abs() <= TIE_SHARE * b.max(1.0);
        if (!tied && a < b) || (tied && first_leg(&t) < first_leg(&best) - TIE_SHARE * b.max(1.0)) {
            best = t;
        }
    }
    best
}

/// The smallest closed shape around each one is what holds it.
pub(super) fn holders(all: &[(Vec<P>, bool)], items: &[Placed]) -> Vec<Option<usize>> {
    let area = |i: usize| (items[i].hi[0] - items[i].lo[0]) * (items[i].hi[1] - items[i].lo[1]);
    let closed: Vec<usize> = (0..all.len()).filter(|j| all[*j].1).collect();
    let mut parent: Vec<Option<usize>> = vec![None; all.len()];
    for i in 0..all.len() {
        let s = items[i].start;
        for j in closed.iter().copied().filter(|j| *j != i) {
            let fits = items[j].lo[0] <= s[0] && s[0] <= items[j].hi[0] && items[j].lo[1] <= s[1] && s[1] <= items[j].hi[1];
            if fits
                && area(j) > area(i)
                && parent[i].is_none_or(|p| area(j) < area(p))
                && inside_even_odd(&[Path::closed(all[j].0.clone())], s)
            {
                parent[i] = Some(j);
            }
        }
    }
    parent
}

/// The order to cut shapes in. Each is sequenced among its neighbours, with what lies inside it cut
/// just before it: a part cut free before its holes would shift under the tool.
pub(super) fn sequence_order(all: &[(Vec<P>, bool)], choices: OrderChoices, from: [f64; 3]) -> Vec<usize> {
    let items: Vec<Placed> = all.iter().map(placed).collect();
    let parent = holders(all, &items);
    let mut held: Vec<Vec<usize>> = vec![Vec::new(); all.len()];
    for (k, p) in parent.iter().enumerate() {
        if let Some(p) = p {
            held[*p].push(k);
        }
    }
    let top: Vec<usize> = (0..all.len()).filter(|k| parent[*k].is_none()).collect();
    let mut out = Vec::with_capacity(all.len());
    if !top.is_empty() {
        walk_level(&top, &items, &held, choices, [from[0], from[1]], None, &mut out);
    }
    out
}

pub(super) fn best_order(items: Vec<(Vec<P>, bool)>, choices: OrderChoices, from: [f64; 3]) -> Vec<(Vec<P>, bool)> {
    if items.is_empty() {
        return items;
    }
    let order = sequence_order(&items, choices, from);
    let mut slots: Vec<Option<(Vec<P>, bool)>> = items.into_iter().map(Some).collect();
    order.into_iter().filter_map(|i| slots[i].take()).collect()
}

pub(super) fn sort_paths(mut items: Vec<(Vec<P>, bool)>, order: Order, from: [f64; 3]) -> Vec<(Vec<P>, bool)> {
    let left = |pts: &[P]| pts.iter().map(|p| p[0]).fold(f64::MAX, f64::min);
    match order {
        Order::AsDrawn => items,
        Order::LeftToRight => {
            items.sort_by(|a, b| left(&a.0).total_cmp(&left(&b.0)));
            items
        }
        Order::Nearest => shortest_way(items, [from[0], from[1]]),
    }
}

/// The order for `shortest_way`, given where each shape starts and ends.
fn shortest_order(ends: &[(P, P)], from: P) -> Vec<usize> {
    let gap = |a: P, b: P| (a[0] - b[0]).hypot(a[1] - b[1]);
    let mut left: Vec<usize> = (0..ends.len()).collect();
    let mut out: Vec<usize> = Vec::with_capacity(ends.len());
    let mut at = from;
    while !left.is_empty() {
        let i = (0..left.len()).min_by(|a, b| gap(ends[left[*a]].0, at).total_cmp(&gap(ends[left[*b]].0, at))).unwrap_or(0);
        let item = left.swap_remove(i);
        at = ends[item].1;
        out.push(item);
    }
    // Turning a stretch round is only as simple as this if each shape ends where it starts.
    let same_ends = ends.iter().all(|e| e.0 == e.1);
    if !same_ends || out.len() < 3 || out.len() > MOST_SHAPES_TO_UNCROSS {
        return out;
    }
    let spot = |list: &[usize], k: usize| ends[list[k]].0;
    for _ in 0..12 {
        let mut better = false;
        for i in 0..out.len() - 1 {
            let before = if i == 0 { from } else { spot(&out, i - 1) };
            for j in i + 1..out.len() {
                let (first, last) = (spot(&out, i), spot(&out, j));
                let now = gap(before, first) + if j + 1 < out.len() { gap(last, spot(&out, j + 1)) } else { 0.0 };
                let then = gap(before, last) + if j + 1 < out.len() { gap(first, spot(&out, j + 1)) } else { 0.0 };
                if then < now - crate::geom::SAME {
                    out[i..=j].reverse();
                    better = true;
                }
            }
        }
        if !better {
            break;
        }
    }
    out
}

/// Turns the stretch between two places in a loop round, or the rest of the loop if that's shorter.
fn turn_round(order: &mut [usize], place: &mut [usize], from: usize, to: usize) {
    let m = order.len();
    let inside = (to + m - from) % m + 1;
    let (mut a, mut b, swaps) = if inside * 2 <= m { (from, to, inside / 2) } else { ((to + 1) % m, (from + m - 1) % m, (m - inside) / 2) };
    for _ in 0..swaps {
        order.swap(a, b);
        place[order[a]] = a;
        place[order[b]] = b;
        a = (a + 1) % m;
        b = (b + m - 1) % m;
    }
}

/// Undoes crossings in a loop for as long as that shortens it, and says by how much it did.
fn uncross(
    order: &mut [usize],
    place: &mut [usize],
    near: &[Vec<usize>],
    gap: &dyn Fn(usize, usize) -> f64,
    mut waiting: Vec<usize>,
) -> f64 {
    let m = order.len();
    let mut saved = 0.0;
    while let Some(a) = waiting.pop() {
        'tries: for ahead in [true, false] {
            let step = |at: usize| if ahead { (at + 1) % m } else { (at + m - 1) % m };
            let b = order[step(place[a])];
            let ab = gap(a, b);
            for c in near[a].iter().copied() {
                let ac = gap(a, c);
                if ac >= ab {
                    break;
                }
                let d = order[step(place[c])];
                if c == b || d == a {
                    continue;
                }
                let better = ab + gap(c, d) - ac - gap(b, d);
                if better > crate::geom::SAME {
                    if ahead {
                        turn_round(order, place, place[b], place[c]);
                    } else {
                        turn_round(order, place, place[a], place[d]);
                    }
                    saved += better;
                    waiting.extend([a, b, c, d]);
                    break 'tries;
                }
            }
        }
    }
    saved
}

fn typical_size(mut sizes: Vec<f64>) -> f64 {
    sizes.sort_by(f64::total_cmp);
    let n = sizes.len();
    let (from, to) = (((n as f64 * SIZE_TRIM) as usize), n - (n as f64 * SIZE_TRIM) as usize);
    let kept = &sizes[from..to.max(from + 1).min(n)];
    kept.iter().sum::<f64>() / kept.len().max(1) as f64
}

// Each level is ordered from one fixed point, not from wherever the tool will have got to: from
// the start of the shape around the level above, or from the tool's position at the top.
fn walk_level(
    level: &[usize],
    items: &[Placed],
    held: &[Vec<usize>],
    choices: OrderChoices,
    from: P,
    owner: Option<usize>,
    out: &mut Vec<usize>,
) {
    let next_from = owner.map_or(from, |o| items[o].start);
    for i in order_level(items, level, choices, from) {
        if !held[i].is_empty() {
            walk_level(&held[i], items, held, choices, next_from, Some(i), out);
        }
        out.push(i);
    }
}
