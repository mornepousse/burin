//! The order shapes are cut in: nearest first, sweeps across the job, inner shapes before the ones that hold them.

use super::*;
pub(super) use sweep::*;
pub(super) use tour::*;
pub(super) use types::*;

mod sweep;
mod tour;
mod types;

/// Travels this close, as a share, count as the same.
const TIE_SHARE: f64 = 1e-7;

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

/// The order the ticked ways would cut these shapes in, starting from `from`: the numbers a
/// picture of the order shows, worked out as a cut would be.
pub fn order_of_shapes(shapes: &[(Vec<P>, bool)], choices: OrderChoices, from: [f64; 3]) -> Vec<usize> {
    sequence_order(shapes, choices, from)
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
