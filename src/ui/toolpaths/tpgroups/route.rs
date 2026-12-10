//! The order in which to visit places so that the way between them is short.

/// The most places whose route is improved beyond nearest first, as a count.
const MOST_PLACES_IMPROVED: usize = 120;

/// How many rounds of improving such a route gets.
const IMPROVING_ROUNDS: usize = 6;

/// The order to visit places that are entered at `starts` and left at `ends`, beginning from
/// `from`, the travel between them as short as can be found: nearest first, then stretches turned
/// round or moved elsewhere while that shortens it.
pub(crate) fn route(starts: &[[f64; 2]], ends: &[[f64; 2]], from: [f64; 2]) -> Vec<usize> {
    let n = starts.len();
    let gap = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    let mut order: Vec<usize> = Vec::with_capacity(n);
    let mut left: Vec<usize> = (0..n).collect();
    let mut at = from;
    while !left.is_empty() {
        let k = (0..left.len()).min_by(|a, b| gap(at, starts[left[*a]]).total_cmp(&gap(at, starts[left[*b]]))).unwrap_or(0);
        let next = left.swap_remove(k);
        at = ends[next];
        order.push(next);
    }
    // Worth improving up to a few hundred places; past that nearest first is kept.
    if !(3..=MOST_PLACES_IMPROVED).contains(&n) {
        return order;
    }
    let cost = |o: &[usize]| {
        let (mut at, mut sum) = (from, 0.0);
        for k in o {
            sum += gap(at, starts[*k]);
            at = ends[*k];
        }
        sum
    };
    let mut best = cost(&order);
    for _ in 0..IMPROVING_ROUNDS {
        let mut better = false;
        // A stretch turned round.
        for i in 0..n - 1 {
            for j in i + 1..n {
                order[i..=j].reverse();
                let c = cost(&order);
                if c + crate::geom::SAME < best {
                    best = c;
                    better = true;
                } else {
                    order[i..=j].reverse();
                }
            }
        }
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
                    if c + crate::geom::SAME < best {
                        best = c;
                        order = tried;
                        better = true;
                    }
                }
            }
        }
        if !better {
            break;
        }
    }
    order
}
