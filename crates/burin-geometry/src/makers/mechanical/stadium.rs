//! A slot with round ends, as a cutter cuts it going once along: for a screw that can be moved along it.

use crate::geom::P;
use std::f64::consts::PI;

/// How many straight lines each round end is drawn with.
const END_STEPS: usize = 12;

/// The outline of a slot `length` long, end to end, and `width` wide, standing upright round `centre`, anticlockwise.
pub(super) fn upright_slot(centre: P, length: f64, width: f64) -> Vec<P> {
    let radius = width / 2.0;
    let reach = (length / 2.0 - radius).max(0.0);
    let mut outline = Vec::new();
    for step in 0..=END_STEPS {
        let angle = PI + PI * step as f64 / END_STEPS as f64;
        outline.push([centre[0] + radius * angle.cos(), centre[1] - reach + radius * angle.sin()]);
    }
    for step in 0..=END_STEPS {
        let angle = PI * step as f64 / END_STEPS as f64;
        outline.push([centre[0] + radius * angle.cos(), centre[1] + reach + radius * angle.sin()]);
    }
    outline
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::signed_area;

    #[test]
    fn it_is_as_long_and_as_wide_as_asked_and_turns_anticlockwise() {
        let slot = upright_slot([10.0, 20.0], 30.0, 8.0);
        let low = slot.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
        let high = slot.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
        let left = slot.iter().map(|p| p[0]).fold(f64::MAX, f64::min);
        let right = slot.iter().map(|p| p[0]).fold(f64::MIN, f64::max);
        assert!((high - low - 30.0).abs() < 1e-9 && (right - left - 8.0).abs() < 1e-9);
        assert!(signed_area(&slot) > 0.0);
    }
}
