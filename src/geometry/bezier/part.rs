//! Part of a curve: the points along it, and other anchors put in its place.

use super::{sample, Anchor};
use crate::geometry::geom::P;

/// Points along the curve from anchor `from` on to anchor `to`, past the start of a loop if need be.
pub fn part_points(anchors: &[Anchor], closed: bool, from: usize, to: usize) -> Vec<P> {
    sample(&part(anchors, closed, from, to), false)
}

/// The curve with `new` in place of its part from anchor `from` on to anchor `to`, and which two
/// anchors the new part now starts and ends at. The rest keeps its anchors and handles.
pub(crate) fn put_part(anchors: &[Anchor], closed: bool, from: usize, to: usize, new: &[Anchor]) -> (Vec<Anchor>, [usize; 2]) {
    let (Some(first), Some(last)) = (new.first(), new.last()) else { return (anchors.to_vec(), [from, to]) };
    let start = Anchor { on: first.on, ..anchors[from] };
    let end = Anchor { back: last.back, ..anchors[to] };
    let between = &new[1..new.len() - 1];
    if closed && to <= from {
        // The part goes past the first anchor: the loop is written from the part's start.
        if to == from {
            let only = Anchor { on: first.on, back: last.back, ..anchors[from] };
            return ([&[only][..], between].concat(), [0, 0]);
        }
        let out = [&[start][..], between, &[end], &anchors[to + 1..from]].concat();
        let at = 1 + between.len();
        return (out, [0, at]);
    }
    let out = [&anchors[..from], &[start], between, &[end], &anchors[to + 1..]].concat();
    (out, [from, from + 1 + between.len()])
}

/// The anchors from one to another, as a curve of its own.
fn part(anchors: &[Anchor], closed: bool, from: usize, to: usize) -> Vec<Anchor> {
    if closed && to <= from {
        [&anchors[from..], &anchors[..=to]].concat()
    } else {
        anchors[from..=to].to_vec()
    }
}
