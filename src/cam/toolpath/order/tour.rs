//! The shortest way round the shapes: nearest first, then a tour untangled where it crosses itself.

use super::*;

/// Past this many, working out a better way would take longer than it is worth.
const MOST_SHAPES_TO_UNCROSS: usize = 3000;

/// How many of the nearest spots each one tries joining up with.
const TOUR_NEIGHBOURS: usize = 8;
/// The most any stretch moves when the way round is shaken up.
const TOUR_SHAKE: usize = 50;

/// A short way round: always on to the nearest, then undoing wherever the way crosses itself.
pub(in crate::cam::toolpath) fn shortest_way(items: Vec<(Vec<P>, bool)>, from: P) -> Vec<(Vec<P>, bool)> {
    let ends: Vec<(P, P)> = items.iter().map(|item| (item.0[0], end_of(item))).collect();
    let order = shortest_order(&ends, from);
    let mut slots: Vec<Option<(Vec<P>, bool)>> = items.into_iter().map(Some).collect();
    order.into_iter().filter_map(|i| slots[i].take()).collect()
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
                if then < now - crate::geometry::geom::SAME {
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

/// The Shortest Path way: a closed loop through the tool's position and every spot, shortened as far
/// as it will go, then started from the tool.
pub(in crate::cam::toolpath) fn shortest_tour(spots: &[P], from: P) -> Vec<usize> {
    let n = spots.len();
    if n < 3 {
        return (0..n).collect();
    }
    let at = |k: usize| if k == 0 { from } else { spots[k - 1] };
    let gap = |a: usize, b: usize| (at(a)[0] - at(b)[0]).hypot(at(a)[1] - at(b)[1]);
    let m = n + 1;
    let mut order = nearest_first(m, &gap);
    if n <= MOST_SHAPES_TO_UNCROSS {
        let mut place = vec![0; m];
        for (k, o) in order.iter().enumerate() {
            place[*o] = k;
        }
        let near = nearest_few(m, &gap);
        uncross(&mut order, &mut place, &near, &gap, (0..m).collect());
        if m >= 8 {
            shake(&mut order, &mut place, &near, &gap);
        }
    }
    let start = order.iter().position(|o| *o == 0).unwrap_or(0);
    (1..m).map(|k| order[(start + k) % m] - 1).collect()
}

/// A loop through `m` spots from the first, on to the nearest one left each time.
fn nearest_first(m: usize, gap: &dyn Fn(usize, usize) -> f64) -> Vec<usize> {
    let mut order: Vec<usize> = Vec::with_capacity(m);
    order.push(0);
    let mut left: Vec<usize> = (1..m).collect();
    while !left.is_empty() {
        let last = order[order.len() - 1];
        let k = (0..left.len()).min_by(|a, b| gap(last, left[*a]).total_cmp(&gap(last, left[*b]))).unwrap_or(0);
        order.push(left.swap_remove(k));
    }
    order
}

/// For each of `m` spots, the few others nearest it, the nearest first.
fn nearest_few(m: usize, gap: &dyn Fn(usize, usize) -> f64) -> Vec<Vec<usize>> {
    (0..m)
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
        .collect()
}

/// Shake up a stretch by swapping two runs of spots, and keep it if that ends up shorter.
fn shake(order: &mut [usize], place: &mut [usize], near: &[Vec<usize>], gap: &dyn Fn(usize, usize) -> f64) {
    let m = order.len();
    let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut roll = |below: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % below
    };
    let (mut kept_order, mut kept_place) = (order.to_vec(), place.to_vec());
    for _ in 0..m / 10 {
        let most = TOUR_SHAKE.min((m - 2) / 2);
        let (p, one, two) = (roll(m), 1 + roll(most), 1 + roll(most));
        let cell = |k: usize| (p + k) % m;
        let (before, a0, a1, b0, b1, after) =
            (order[cell(0)], order[cell(1)], order[cell(one)], order[cell(one + 1)], order[cell(one + two)], order[cell(one + two + 1)]);
        let added = gap(before, b0) + gap(b1, a0) + gap(a1, after) - gap(before, a0) - gap(a1, b0) - gap(b1, after);
        let first: Vec<usize> = (1..=one).map(|k| order[cell(k)]).collect();
        let second: Vec<usize> = (one + 1..=one + two).map(|k| order[cell(k)]).collect();
        for (k, o) in second.iter().chain(&first).enumerate() {
            order[cell(k + 1)] = *o;
            place[*o] = cell(k + 1);
        }
        let saved = uncross(order, place, near, gap, vec![before, a0, a1, b0, b1, after]);
        if added - saved < -1e-9 {
            kept_order.copy_from_slice(order);
            kept_place.copy_from_slice(place);
        } else {
            order.copy_from_slice(&kept_order);
            place.copy_from_slice(&kept_place);
        }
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
                if better > crate::geometry::geom::SAME {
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
