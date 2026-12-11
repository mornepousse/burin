//! How a pocket's rings hang together: which one each is inside.

use super::types::RingKin;
use super::*;

/// Each ring's parent, the ring of the level around it that turns the same way and lies nearest,
/// as two lists per parent: its inner rings, and the strokes along the middle that follow it.
/// The strokes are cut once the ring is: after the rings round
/// a round pocket's centre, after the ring round a band's bend, as in the saved jobs (the
/// tree of rings is walked from the outside in, a stroke starting
/// a chain of its own).
pub(super) fn ring_parents(rings: &[Vec<Vec<P>>], stroke_from: &[usize]) -> (RingKin, RingKin) {
    let is_stroke = |i: usize, j: usize| stroke_from.get(i).is_some_and(|from| j >= *from);
    let mut children: Vec<Vec<Vec<usize>>> = rings.iter().map(|r| vec![Vec::new(); r.len()]).collect();
    let mut after: Vec<Vec<Vec<usize>>> = rings.iter().map(|r| vec![Vec::new(); r.len()]).collect();
    for i in 1..rings.len() {
        let turns: Vec<bool> = rings[i - 1].iter().map(|r| signed_area(r) > 0.0).collect();
        for (j, ring) in rings[i].iter().enumerate() {
            let p = ring[0];
            let gap = |k: &usize| rings[i - 1][*k].iter().map(|q| (q[0] - p[0]).hypot(q[1] - p[1])).fold(f64::MAX, f64::min);
            let turn = signed_area(ring) > 0.0;
            let all = (0..rings[i - 1].len()).filter(|k| !is_stroke(i - 1, *k));
            let parent = all
                .clone()
                .filter(|k| turns[*k] == turn)
                .min_by(|a, b| gap(a).total_cmp(&gap(b)))
                .or_else(|| all.min_by(|a, b| gap(a).total_cmp(&gap(b))));
            if let Some(k) = parent {
                if is_stroke(i, j) {
                    after[i - 1][k].push(j);
                } else {
                    children[i - 1][k].push(j);
                }
            }
        }
    }
    (children, after)
}
