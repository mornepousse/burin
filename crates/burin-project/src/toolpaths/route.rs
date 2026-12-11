//! The order in which to visit places so that the way between them is short.

/// The most places whose route is improved beyond nearest first, as a count.
const MOST_PLACES_IMPROVED: usize = 120;

/// How many rounds of improving such a route gets.
const IMPROVING_ROUNDS: usize = 6;

/// The order to visit places that are entered at `starts` and left at `ends`, beginning from
/// `from`, the travel between them as short as can be found: nearest first, then stretches turned
/// round or moved elsewhere while that shortens it.
pub fn route(starts: &[[f64; 2]], ends: &[[f64; 2]], from: [f64; 2]) -> Vec<usize> {
    let order = nearest_first(starts, ends, from);
    // Past so many places nearest first is kept.
    if starts.len() > MOST_PLACES_IMPROVED {
        return order;
    }
    improved(order, |o| length(o, starts, ends, from))
}

/// This order with stretches turned round or moved elsewhere while that makes its `cost` less.
pub(super) fn improved(mut order: Vec<usize>, cost: impl Fn(&[usize]) -> f64) -> Vec<usize> {
    if order.len() < 3 {
        return order;
    }
    let mut best = cost(&order);
    for _ in 0..IMPROVING_ROUNDS {
        let mut better = turn_stretches(&mut order, &mut best, &cost);
        better |= move_stretches(&mut order, &mut best, &cost);
        if !better {
            break;
        }
    }
    order
}

/// The distance between two places.
fn gap(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Each time the place entered nearest to where the last one was left.
fn nearest_first(starts: &[[f64; 2]], ends: &[[f64; 2]], from: [f64; 2]) -> Vec<usize> {
    let n = starts.len();
    let mut order: Vec<usize> = Vec::with_capacity(n);
    let mut left: Vec<usize> = (0..n).collect();
    let mut at = from;
    while !left.is_empty() {
        let k = (0..left.len()).min_by(|a, b| gap(at, starts[left[*a]]).total_cmp(&gap(at, starts[left[*b]]))).unwrap_or(0);
        let next = left.swap_remove(k);
        at = ends[next];
        order.push(next);
    }
    order
}

/// The travel between the places taken in this order.
fn length(o: &[usize], starts: &[[f64; 2]], ends: &[[f64; 2]], from: [f64; 2]) -> f64 {
    let (mut at, mut sum) = (from, 0.0);
    for k in o {
        sum += gap(at, starts[*k]);
        at = ends[*k];
    }
    sum
}

/// Turns round each stretch of the route that is shorter that way. Says whether any was.
fn turn_stretches(order: &mut [usize], best: &mut f64, cost: &impl Fn(&[usize]) -> f64) -> bool {
    let n = order.len();
    let mut better = false;
    // A stretch turned round.
    for i in 0..n - 1 {
        for j in i + 1..n {
            order[i..=j].reverse();
            let c = cost(order);
            if c + burin_geometry::geom::SAME < *best {
                *best = c;
                better = true;
            } else {
                order[i..=j].reverse();
            }
        }
    }
    better
}

/// Moves one place, or two or three in a row, wherever that shortens the route. Says whether any
/// was moved.
fn move_stretches(order: &mut Vec<usize>, best: &mut f64, cost: &impl Fn(&[usize]) -> f64) -> bool {
    let n = order.len();
    let mut better = false;
    // One place, or two or three in a row, moved elsewhere.
    for len in 1..=3usize.min(n - 1) {
        for i in 0..=n - len {
            for j in 0..=n - len {
                if j == i {
                    continue;
                }
                let mut tried = order.clone();
                let piece: Vec<usize> = tried.drain(i..i + len).collect();
                let at = j.min(tried.len());
                for (k, p) in piece.into_iter().enumerate() {
                    tried.insert(at + k, p);
                }
                let c = cost(&tried);
                if c + burin_geometry::geom::SAME < *best {
                    *best = c;
                    *order = tried;
                    better = true;
                }
            }
        }
    }
    better
}
