//! Whether a round cutter can get into the hollows of an outline it goes round on the outside: between two teeth, in
//! a groove, in a scoop.

use crate::geom::{dist2_seg, P};

/// How much a disc may go into a line and still count as clear of it, in mm: what rounding leaves.
const SLACK: f64 = 1e-6;

/// Whether a disc of this radius, its middle at `centre`, touches no line of the closed outline: so a cutter of that
/// radius put there, at the bottom of a hollow, is in the clear.
pub(super) fn disc_is_clear(outline: &[P], centre: P, radius: f64) -> bool {
    let wanted = (radius - SLACK).max(0.0).powi(2);
    let count = outline.len();
    for at in 0..count {
        let (from, to) = (outline[at], outline[(at + 1) % count]);
        if dist2_seg(centre, from, to) < wanted {
            return false;
        }
    }
    true
}

/// The radius of the sharpest hollow of a closed outline going anticlockwise: the smallest circle through a point
/// and its two neighbours where the line turns to the right, which is where the outline hollows in. None when it
/// has no hollow. A hollow narrower than the cutter is one it can't get to the bottom of.
pub(super) fn tightest_hollow(outline: &[P]) -> Option<f64> {
    let count = outline.len();
    let mut tightest: Option<f64> = None;
    for at in 0..count {
        let (before, here, after) = (outline[(at + count - 1) % count], outline[at], outline[(at + 1) % count]);
        let (first, second) = ([here[0] - before[0], here[1] - before[1]], [after[0] - here[0], after[1] - here[1]]);
        let turn = first[0] * second[1] - first[1] * second[0];
        if turn >= 0.0 {
            continue;
        }
        let across = [after[0] - before[0], after[1] - before[1]];
        let lengths = first[0].hypot(first[1]) * second[0].hypot(second[1]) * across[0].hypot(across[1]);
        let radius = lengths / (2.0 * turn.abs());
        tightest = Some(tightest.map_or(radius, |least| least.min(radius)));
    }
    tightest
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::circle;

    #[test]
    fn a_disc_inside_a_circle_is_clear_of_it_and_one_across_it_is_not() {
        let round = circle([0.0, 0.0], 10.0);
        assert!(disc_is_clear(&round, [0.0, 0.0], 9.9));
        assert!(!disc_is_clear(&round, [0.0, 0.0], 10.5));
    }

    #[test]
    fn a_circle_turned_clockwise_is_all_hollow_and_its_radius_is_the_tightest() {
        let mut round = circle([0.0, 0.0], 10.0);
        round.reverse();
        let radius = tightest_hollow(&round).unwrap_or(0.0);
        assert!((radius - 10.0).abs() < 1e-6, "{radius}");
        assert!(tightest_hollow(&circle([0.0, 0.0], 10.0)).is_none());
    }
}
