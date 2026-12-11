//! Slivers taken out of a loop.

use super::SNAP_GRID;
use crate::geometry::geom::{signed_area, P};

/// A loop with its slivers taken out: where it comes back to a point it has already passed, the
/// part in between is a loop of its own, dropped when it is only a sliver (narrower on average
/// than a few grid steps), kept in place otherwise.
pub(crate) fn drop_spikes(l: Vec<P>) -> Vec<P> {
    // Twice, the second time starting halfway round, so a sliver across the loop's start goes too.
    let once = drop_spikes_from_start(l);
    let half = once.len() / 2;
    let mut turned = once;
    turned.rotate_left(half);
    let mut out = drop_spikes_from_start(turned);
    while out.len() > 1 && out.first() == out.last() {
        out.pop();
    }
    out
}

fn drop_spikes_from_start(l: Vec<P>) -> Vec<P> {
    let thin = |part: &[P]| {
        let perimeter: f64 =
            (0..part.len()).map(|k| (part[(k + 1) % part.len()][0] - part[k][0]).hypot(part[(k + 1) % part.len()][1] - part[k][1])).sum();
        part.len() < 3 || 2.0 * signed_area(part).abs() / perimeter.max(crate::geometry::geom::NIL) <= SNAP_GRID * 10.0
    };
    let mut out: Vec<P> = Vec::with_capacity(l.len());
    for p in l {
        if let Some(i) = out.iter().rposition(|q| *q == p) {
            if thin(&out[i..]) {
                out.truncate(i + 1);
                continue;
            }
        }
        out.push(p);
    }
    out
}
