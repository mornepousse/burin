//! A slot through a board for a tab that crosses it at a slant: the cut is a rectangle turned in the board's own
//! plane, so it is a straight cut all the same. The tab itself is drawn square to the board it enters.

use crate::boxes::outline::finished;
use crate::geom::regions::{grown, overlay};
use crate::geom::P;
use i_overlay::core::overlay_rule::OverlayRule;

/// How far a grown outline may stray from the round, in mm: only whether two outlines meet matters here.
const SAG: f64 = 0.05;

/// The outline of a slot of this size, its middle at `centre`, its first side (the length of the tab) turned
/// by `turn` radians from the board's x axis, every corner cleared by a relief of radius `relief` so the tab's square
/// corners go in. Going clockwise, so each corner of the hole is an inside corner of the board.
pub(super) fn tilted_slot(centre: P, size: [f64; 2], turn: f64, relief: f64) -> Vec<P> {
    let (along, across) = ([turn.cos(), turn.sin()], [-turn.sin(), turn.cos()]);
    let (half_along, half_across) = (size[0] / 2.0, size[1] / 2.0);
    let corner = |s: f64, c: f64| {
        let (a, b) = (s * half_along, c * half_across);
        [centre[0] + along[0] * a + across[0] * b, centre[1] + along[1] * a + across[1] * b]
    };
    let corners = [corner(-1.0, -1.0), corner(-1.0, 1.0), corner(1.0, 1.0), corner(1.0, -1.0)];
    finished(&corners, relief)
}

/// Whether two closed outlines are at least `wood` apart: grown by half of it each, they still don't meet.
pub(super) fn are_apart(one: &[P], other: &[P], wood: f64) -> bool {
    let half = wood / 2.0;
    let first = grown(&[one.to_vec()], half, false, SAG);
    let second = grown(&[other.to_vec()], half, false, SAG);
    overlay(&first, &second, OverlayRule::Intersect).is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::signed_area;

    #[test]
    fn a_slot_not_turned_is_a_plain_rectangle_with_its_reliefs() {
        let slot = tilted_slot([10.0, 20.0], [30.0, 8.0], 0.0, 3.0);
        let left = slot.iter().map(|p| p[0]).fold(f64::MAX, f64::min);
        let right = slot.iter().map(|p| p[0]).fold(f64::MIN, f64::max);
        assert!(left <= -5.0 + 1e-9 && right >= 25.0 - 1e-9, "{left} {right}");
        assert!(signed_area(&slot) < 0.0, "it turns clockwise");
    }

    #[test]
    fn a_slot_turned_a_quarter_is_as_tall_as_it_was_long() {
        let slot = tilted_slot([0.0, 0.0], [30.0, 8.0], std::f64::consts::FRAC_PI_2, 3.0);
        let high = slot.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
        assert!(high >= 15.0 - 1e-9, "{high}");
    }

    #[test]
    fn two_slots_are_apart_when_the_wood_between_is_enough() {
        let one = tilted_slot([0.0, 0.0], [20.0, 8.0], 0.0, 0.0);
        let near = tilted_slot([0.0, 12.0], [20.0, 8.0], 0.0, 0.0);
        let far = tilted_slot([0.0, 20.0], [20.0, 8.0], 0.0, 0.0);
        assert!(!are_apart(&one, &near, 6.0), "4 mm of wood is not 6");
        assert!(are_apart(&one, &far, 6.0), "12 mm of wood is");
    }
}
