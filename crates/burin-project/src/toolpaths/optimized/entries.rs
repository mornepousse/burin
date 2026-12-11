//! The order of the parts and where each cut starts, chosen together so that the tool travels least.

use crate::toolpaths::route::{improved, route};
use burin_cam::toolpath::{Cut, CutStart};
use burin_geometry::geom::{P, SAME};

/// The most parts whose order is also looked for by the nearest place each can start.
const MOST_PARTS_BY_ENTRY: usize = 300;
/// The most parts whose order is improved with the places each can start in mind.
const MOST_PARTS_IMPROVED: usize = 40;
/// How many times the order and the starts are each looked for again from the other.
const ROUNDS: usize = 3;

/// One way of making a cut: where the tool comes down and where it is when it is done.
pub(super) struct Way {
    entry: P,
    exit: P,
    /// How it is started, or None as it was made.
    pub(super) start: Option<CutStart>,
}

impl Way {
    /// The ways of making this cut, as it was made first; only that one unless it may be `moved`.
    pub(super) fn all(cut: &Cut, moved: bool, pocket: bool) -> Vec<Way> {
        let (a, b) = (cut.moves[0].p, cut.moves[cut.moves.len() - 1].p);
        let mut ways = vec![Way { entry: [a[0], a[1]], exit: [b[0], b[1]], start: None }];
        if moved {
            ways.extend(cut.other_starts(pocket).into_iter().map(|s| Way { entry: s.entry, exit: s.exit, start: Some(s) }));
        }
        ways
    }
}

/// The cuts in the order they are made, each with which of its `ways` it is made: the parts in the
/// shortest way found from `from`, each part's cuts in their order.
pub(super) fn shortest(parts: &[Vec<usize>], ways: &[Vec<Way>], from: P) -> Vec<(usize, usize)> {
    let mut orders = vec![order_as_made(parts, |_| 0, ways, from)];
    if parts.len() <= MOST_PARTS_BY_ENTRY && ways.iter().any(|w| w.len() > 1) {
        orders.push(nearest_entries(parts, ways, from));
    }
    if orders.len() > 1 && parts.len() <= MOST_PARTS_IMPROVED {
        let better: Vec<Vec<usize>> = orders.iter().map(|o| improved(o.clone(), |o| travel_by_entry(o, parts, ways, from))).collect();
        orders.extend(better);
    }
    let mut best: Option<(f64, Vec<(usize, usize)>)> = None;
    for mut order in orders {
        for _ in 0..ROUNDS {
            let cuts: Vec<usize> = order.iter().flat_map(|k| parts[*k].iter().copied()).collect();
            let (travel, chosen) = best_ways(&cuts, ways, from);
            let mut way_of = vec![0; ways.len()];
            for (i, w) in cuts.iter().zip(&chosen) {
                way_of[*i] = *w;
            }
            if best.as_ref().is_none_or(|(b, _)| travel + SAME < *b) {
                best = Some((travel, cuts.into_iter().zip(chosen).collect()));
            }
            let next = order_as_made(parts, |i| way_of[i], ways, from);
            if next == order {
                break;
            }
            order = next;
        }
    }
    best.map_or_else(Vec::new, |(_, cuts)| cuts)
}

/// The order of the parts with every cut made the way `way_of` says.
fn order_as_made(parts: &[Vec<usize>], way_of: impl Fn(usize) -> usize, ways: &[Vec<Way>], from: P) -> Vec<usize> {
    let way = |i: usize| &ways[i][way_of(i)];
    let starts: Vec<P> = parts.iter().map(|p| way(p[0]).entry).collect();
    let ends: Vec<P> = parts.iter().map(|p| way(p[p.len() - 1]).exit).collect();
    route(&starts, &ends, from)
}

/// Each time the part that can be started nearest to where the last one was left.
fn nearest_entries(parts: &[Vec<usize>], ways: &[Vec<Way>], from: P) -> Vec<usize> {
    let mut left: Vec<usize> = (0..parts.len()).collect();
    let mut order = Vec::with_capacity(parts.len());
    let mut at = from;
    while !left.is_empty() {
        let far = |k: usize| nearest_way(&ways[parts[k][0]], at).map_or(f64::MAX, |w| gap(at, w.entry));
        let next = (0..left.len()).min_by(|a, b| far(left[*a]).total_cmp(&far(left[*b]))).unwrap_or(0);
        let part = left.swap_remove(next);
        for i in &parts[part] {
            at = nearest_way(&ways[*i], at).map_or(at, |w| w.exit);
        }
        order.push(part);
    }
    order
}

/// How far the tool travels with the parts in this order, each cut started at the nearest place it can.
fn travel_by_entry(order: &[usize], parts: &[Vec<usize>], ways: &[Vec<Way>], from: P) -> f64 {
    let (mut at, mut sum) = (from, 0.0);
    for i in order.iter().flat_map(|k| &parts[*k]) {
        if let Some(w) = nearest_way(&ways[*i], at) {
            sum += gap(at, w.entry);
            at = w.exit;
        }
    }
    sum
}

/// The way that starts nearest to `at`.
fn nearest_way(ways: &[Way], at: P) -> Option<&Way> {
    ways.iter().min_by(|a, b| gap(at, a.entry).total_cmp(&gap(at, b.entry)))
}

/// The ways of making these cuts, in this order, that travel least, and how far that is. Of ways as
/// short, the first: the cut as it was made.
fn best_ways(cuts: &[usize], ways: &[Vec<Way>], from: P) -> (f64, Vec<usize>) {
    // For each cut and each of its ways: the shortest travel up to there, and the way before it.
    let mut steps: Vec<Vec<(f64, usize)>> = Vec::with_capacity(cuts.len());
    for (n, i) in cuts.iter().enumerate() {
        let step = ways[*i]
            .iter()
            .map(|w| match n.checked_sub(1) {
                None => (gap(from, w.entry), 0),
                Some(b) => {
                    let before = &ways[cuts[b]];
                    least((0..before.len()).map(|k| steps[b][k].0 + gap(before[k].exit, w.entry)))
                }
            })
            .collect();
        steps.push(step);
    }
    let Some(last) = steps.last() else { return (0.0, Vec::new()) };
    let (travel, mut way) = least(last.iter().map(|s| s.0));
    let mut chosen = vec![0; cuts.len()];
    for n in (0..cuts.len()).rev() {
        chosen[n] = way;
        way = steps[n][way].1;
    }
    (travel, chosen)
}

/// The least of these, and which it is: the first of those as small.
fn least(values: impl Iterator<Item = f64>) -> (f64, usize) {
    let mut best = (f64::MAX, 0);
    for (k, v) in values.enumerate() {
        if v + SAME < best.0 {
            best = (v, k);
        }
    }
    best
}

fn gap(a: P, b: P) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
