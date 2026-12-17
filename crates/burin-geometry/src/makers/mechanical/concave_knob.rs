//! A round knob with scoops round its edge to grip it by: the scoops are arcs dipping into the rim, between stretches
//! of the round rim that are left as they were. A scoop is cut with the cutter inside it, so one with a tighter
//! curve than the cutter's is refused.

use super::cutter_reach::tightest_hollow;
use super::knob_centre::KnobCentre;
use crate::geom::P;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};
use std::f64::consts::{PI, TAU};

/// How many straight lines a stretch of the round rim is drawn with, per scoop.
const RIM_STEPS: usize = 12;
/// How many straight lines a scoop is drawn with: an even number, so a point is at the bottom of the scoop.
const SCOOP_STEPS: usize = 16;
/// How far the arc of a scoop may turn on each side of its middle, in degrees: a scoop is never more than a little
/// less than a half circle.
const MOST_TURN_DEGREES: f64 = 85.0;

/// The knob's settings; lengths in mm. The share is how much of the rim, in hundredths, the scoops take; the angle
/// is how sharply a scoop leaves the rim, higher for a deeper scoop.
const SETTINGS: &[Setting] = &[
    Setting::length("diameter", "Diameter of the knob", 60.0, 30.0, 200.0),
    Setting::count("scoops", "Scoops", 6, 3, 12),
    Setting::count("share", "Share of the rim the scoops take (%)", 60, 30, 90),
    Setting::angle("angle", "Angle between the rim and a scoop", 70.0, 30.0, 85.0),
    Setting::length("bolt", "Bolt hole", 6.0, 3.0, 40.0),
    Setting::length("head", "Width of the bolt head (0 for no pocket)", 10.0, 0.0, 60.0),
    Setting::length("head_depth", "Depth of the pocket for the head", 6.0, 1.0, 17.0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "concave_knob",
    family: Family::Mechanical,
    name: "Scooped Knob",
    about: "A round knob with scoops round its edge to grip it by, and a hole for a bolt with a pocket for its head.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The knob: its outline, its bolt hole and the pocket for the head.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let radius = values.get("diameter") / 2.0;
    let scoops = values.count("scoops");
    let share = values.count("share") as f64 / 100.0;
    let angle = values.get("angle").to_radians();
    let (outline, deepest) = scooped_outline(radius, scoops, share, angle)?;
    if let Some(hollow) = tightest_hollow(&outline) {
        if 2.0 * hollow < common.cutter() {
            return Err(MakerProblem::NarrowerThanCutter { what: "A scoop of the knob", width: 2.0 * hollow });
        }
    }
    let centre = [radius, radius];
    let moved: Vec<P> = outline.iter().map(|p| [p[0] + centre[0], p[1] + centre[1]]).collect();
    let middle = KnobCentre::new(values.get("bolt"), values.get("head"), values.get("head_depth"));
    Ok(vec![middle.made(Piece::new("Knob", moved), centre, deepest, common)?])
}

/// The outline round the origin, and how near the middle it goes: `scoops` scoops each taking `share` of its
/// stretch of the rim, leaving the rim at `angle` to it, round a rim of this radius. Refused when the angle is too
/// small to reach into a scoop of that width.
fn scooped_outline(radius: f64, scoops: usize, share: f64, angle: f64) -> Result<(Vec<P>, f64), MakerProblem> {
    let half_width = share * PI / scoops as f64;
    let half_turn = angle - half_width;
    if half_turn <= 0.0 || half_turn > MOST_TURN_DEGREES.to_radians() {
        return Err(MakerProblem::NoRoom { what: "The scoops don't fit the rim at this angle" });
    }
    let chord = 2.0 * radius * half_width.sin();
    let scoop_radius = chord / (2.0 * half_turn.sin());
    let dip = scoop_radius * (1.0 - half_turn.cos());
    let deepest = radius * half_width.cos() - dip;
    let step = TAU / scoops as f64;
    let mut outline = Vec::new();
    for k in 0..scoops {
        let middle = step * k as f64;
        // The scoop is an arc whose middle is on the line from the knob's middle through the scoop's, farther out
        // than the scoop's bottom by the arc's radius. It is drawn from its end before the middle to its end after it.
        let arc_distance = deepest + scoop_radius;
        let arc_centre = [arc_distance * middle.cos(), arc_distance * middle.sin()];
        for part in 0..=SCOOP_STEPS {
            let turn = half_turn - 2.0 * half_turn * part as f64 / SCOOP_STEPS as f64;
            let seen_from_arc = middle + PI + turn;
            outline.push([arc_centre[0] + scoop_radius * seen_from_arc.cos(), arc_centre[1] + scoop_radius * seen_from_arc.sin()]);
        }
        let (rim_from, rim_to) = (middle + half_width, middle + step - half_width);
        for part in 1..RIM_STEPS {
            let between = rim_from + (rim_to - rim_from) * part as f64 / RIM_STEPS as f64;
            outline.push([radius * between.cos(), radius * between.sin()]);
        }
    }
    Ok((outline, deepest))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::makers::find;

    /// The pieces at the start but for these.
    fn made(changes: &[(&str, f64)]) -> Result<Vec<Piece>, MakerProblem> {
        let mut values = Values::starting(SETTINGS);
        for (key, v) in changes {
            values.set(SETTINGS.iter().find(|s| s.key() == *key).unwrap(), *v);
        }
        MAKER.pieces(&values, &Common::new(18.0, 6.0, 0.1))
    }

    #[test]
    fn it_is_in_the_catalogue() {
        assert!(find("concave_knob").is_some_and(|m| m.family == Family::Mechanical));
    }

    #[test]
    fn a_knob_of_6_scoops_has_6_dips_and_is_as_wide_as_asked() {
        let knob = made(&[]).unwrap().remove(0);
        assert!((knob.size()[0] - 60.0).abs() < 1e-6 || (knob.size()[1] - 60.0).abs() < 1e-6, "{:?}", knob.size());
        let (outline, deepest) = scooped_outline(30.0, 6, 0.6, 70.0_f64.to_radians()).unwrap();
        let bottoms = outline.iter().filter(|p| (p[0].hypot(p[1]) - deepest).abs() < 1e-9).count();
        assert_eq!(bottoms, 6);
        assert!(deepest < 30.0 && deepest > 15.0, "{deepest}");
    }

    #[test]
    fn a_scoop_cut_by_the_cutter_is_no_tighter_than_the_cutter() {
        let knob = made(&[]).unwrap().remove(0);
        let hollow = tightest_hollow(knob.outline()).unwrap();
        assert!(hollow >= 3.0, "{hollow}");
    }

    #[test]
    fn scoops_tighter_than_the_cutter_are_refused() {
        let refused = made(&[("diameter", 30.0), ("scoops", 12.0)]);
        assert!(matches!(refused, Err(MakerProblem::NarrowerThanCutter { what: "A scoop of the knob", .. })), "{refused:?}");
    }

    #[test]
    fn a_scoop_wider_than_its_angle_allows_is_refused() {
        let refused = made(&[("scoops", 3.0), ("share", 90.0), ("angle", 30.0)]);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }

    #[test]
    fn the_bolt_hole_and_the_pocket_for_its_head_are_in_the_middle() {
        let knob = made(&[]).unwrap().remove(0);
        assert_eq!(knob.pockets().len(), 1);
        assert_eq!(knob.drills().len() + knob.cuts().len(), 1);
        assert!(made(&[("head", 0.0)]).unwrap()[0].pockets().is_empty());
    }
}
