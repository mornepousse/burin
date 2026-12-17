//! The outline of a gear with straight teeth whose flanks are involutes of a circle, as gears of a given tooth size
//! (the module: the pitch circle's diameter divided by the number of teeth) and number of teeth are drawn. The flanks
//! start at the root circle, or at the base circle when that is higher, with a short straight line down to the root.
//!
//! Every tooth is a little thinner than its space is wide, by the play of the joints, so two gears of one tooth size
//! turn without jamming.

use super::cutter_reach::disc_is_clear;
use crate::geom::P;
use std::f64::consts::{PI, TAU};

/// The angle at which two teeth push on each other, in degrees: the usual one.
const PRESSURE_ANGLE_DEGREES: f64 = 20.0;
/// How far a tooth rises above the pitch circle, as a share of the tooth size.
const ADDENDUM: f64 = 1.0;
/// How far the root of the space between teeth is under the pitch circle, as a share of the tooth size.
const DEDENDUM: f64 = 1.25;
/// How many straight lines a flank is drawn with.
const FLANK_STEPS: usize = 8;
/// How many straight lines the bottom of a space between teeth is drawn with.
const ROOT_STEPS: usize = 4;

/// The size of a gear, worked out from its tooth size and its number of teeth. Lengths in mm, angles in radians.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct GearProfile {
    teeth: usize,
    tip_radius: f64,
    root_radius: f64,
    base_radius: f64,
    /// Half the angle a tooth fills on the base circle, less the play.
    base_half_angle: f64,
}

impl GearProfile {
    /// The gear with this many teeth of this tooth size, its teeth thinned by `play` at the pitch circle.
    pub(super) fn new(teeth: usize, module: f64, play: f64) -> GearProfile {
        let pitch_radius = module * teeth as f64 / 2.0;
        let pressure = PRESSURE_ANGLE_DEGREES.to_radians();
        let base_radius = pitch_radius * pressure.cos();
        let involute_at_pitch = pressure.tan() - pressure;
        let thinning = play.max(0.0) / (4.0 * pitch_radius);
        let base_half_angle = PI / (2.0 * teeth as f64) + involute_at_pitch - thinning;
        GearProfile {
            teeth,
            tip_radius: pitch_radius + ADDENDUM * module,
            root_radius: pitch_radius - DEDENDUM * module,
            base_radius,
            base_half_angle,
        }
    }

    /// The radius of the tops of the teeth.
    pub(super) fn tip_radius(&self) -> f64 {
        self.tip_radius
    }

    /// The radius of the bottoms of the spaces between teeth.
    pub(super) fn root_radius(&self) -> f64 {
        self.root_radius
    }

    /// How far a tooth's side is turned from its middle, at this radius: the angle shrinks as the tooth rises.
    fn half_angle_at(&self, radius: f64) -> f64 {
        let ratio = (radius / self.base_radius).max(1.0);
        let along = (ratio * ratio - 1.0).sqrt();
        self.base_half_angle - (along - along.atan())
    }

    /// The side of a tooth from its foot up to its tip, as (radius, half angle from the tooth's middle).
    fn flank(&self) -> Vec<(f64, f64)> {
        let mut flank = Vec::new();
        if self.root_radius < self.base_radius {
            flank.push((self.root_radius, self.base_half_angle));
        }
        let start = self.root_radius.max(self.base_radius);
        let along = |radius: f64| ((radius / self.base_radius).powi(2) - 1.0).max(0.0).sqrt();
        let (first, last) = (along(start), along(self.tip_radius));
        for step in 0..=FLANK_STEPS {
            let at = first + (last - first) * step as f64 / FLANK_STEPS as f64;
            let radius = self.base_radius * (1.0 + at * at).sqrt();
            flank.push((radius, self.half_angle_at(radius)));
        }
        flank
    }

    /// How wide a tooth's top is, as an angle: nothing or less when its two sides have met below it.
    pub(super) fn tip_half_angle(&self) -> f64 {
        self.half_angle_at(self.tip_radius)
    }

    /// The angle of a space between two teeth at its root: nothing or less when the teeth fill all the circle.
    pub(super) fn root_gap_angle(&self) -> f64 {
        let foot = self.flank().first().map_or(self.base_half_angle, |(_, half)| *half);
        TAU / self.teeth as f64 - 2.0 * foot
    }

    /// How wide a space between two teeth is at its root, straight across, in mm.
    pub(super) fn root_gap(&self) -> f64 {
        2.0 * self.root_radius * (self.root_gap_angle() / 2.0).max(0.0).sin()
    }

    /// The closed outline anticlockwise round `centre`: each tooth with its two flanks, then the root between it
    /// and the next.
    pub(super) fn outline(&self, centre: P) -> Vec<P> {
        let flank = self.flank();
        let at = |radius: f64, angle: f64| [centre[0] + radius * angle.cos(), centre[1] + radius * angle.sin()];
        let foot = flank.first().map_or(0.0, |(_, half)| *half);
        let step = TAU / self.teeth as f64;
        let mut outline = Vec::new();
        for tooth in 0..self.teeth {
            let middle = step * tooth as f64;
            for (radius, half) in &flank {
                outline.push(at(*radius, middle - half));
            }
            outline.push(at(self.tip_radius, middle));
            for (radius, half) in flank.iter().rev() {
                outline.push(at(*radius, middle + half));
            }
            for part in 1..ROOT_STEPS {
                let share = part as f64 / ROOT_STEPS as f64;
                let across = (step - 2.0 * foot) * share;
                outline.push(at(self.root_radius, middle + foot + across));
            }
        }
        outline
    }

    /// Whether a cutter of this diameter gets down to the root of the spaces between the teeth: a disc of its size
    /// put on the root in the middle of a space touches no tooth. A narrower space is left filled in.
    pub(super) fn cutter_reaches_the_roots(&self, cutter: f64) -> bool {
        let middle = PI / self.teeth as f64;
        let distance = self.root_radius + cutter / 2.0;
        let centre = [distance * middle.cos(), distance * middle.sin()];
        disc_is_clear(&self.outline([0.0, 0.0]), centre, cutter / 2.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn radius_of(point: P) -> f64 {
        point[0].hypot(point[1])
    }

    #[test]
    fn the_tips_and_roots_are_where_the_tooth_size_puts_them() {
        let gear = GearProfile::new(20, 6.0, 0.0);
        let outline = gear.outline([0.0, 0.0]);
        let highest = outline.iter().map(|p| radius_of(*p)).fold(0.0, f64::max);
        let lowest = outline.iter().map(|p| radius_of(*p)).fold(f64::MAX, f64::min);
        assert!((highest - 66.0).abs() < 1e-9, "{highest}");
        assert!((lowest - 52.5).abs() < 1e-9, "{lowest}");
    }

    #[test]
    fn a_tooth_is_half_the_pitch_wide_on_the_pitch_circle_less_the_play() {
        // 3 teeth of module 6 would be absurd; use 20: the pitch circle is at 60 mm, a pitch is 18.85 mm.
        let (gear, thinner) = (GearProfile::new(20, 6.0, 0.0), GearProfile::new(20, 6.0, 0.4));
        let pitch_width = |gear: &GearProfile| 2.0 * 60.0 * gear.half_angle_at(60.0);
        assert!((pitch_width(&gear) - PI * 6.0 / 2.0).abs() < 1e-9, "{}", pitch_width(&gear));
        // Each of two gears is thinned by half the play, so they have the play between them.
        assert!((pitch_width(&thinner) - (PI * 6.0 / 2.0 - 0.2)).abs() < 1e-9);
    }

    #[test]
    fn a_big_cutter_does_not_reach_the_roots_and_a_small_one_does() {
        let gear = GearProfile::new(16, 6.0, 0.1);
        assert!(gear.cutter_reaches_the_roots(6.0));
        assert!(!gear.cutter_reaches_the_roots(12.0));
    }
}
