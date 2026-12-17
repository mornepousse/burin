//! A round knob whose rim is a wave, to grip it by: the rim goes in and out as many times as there are waves. A dip is
//! cut with the cutter inside it, so waves tighter than the cutter's curve are refused.

use super::cutter_reach::tightest_hollow;
use super::knob_centre::KnobCentre;
use crate::geom::P;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};
use std::f64::consts::TAU;

/// How many straight lines a wave is drawn with: an even number, so a point is at the top of each wave and at the
/// bottom of each dip.
const WAVE_STEPS: usize = 32;

/// The knob's settings; lengths in mm. The depth is how far the bottom of a dip is under the top of a wave.
const SETTINGS: &[Setting] = &[
    Setting::length("diameter", "Diameter of the knob", 60.0, 40.0, 200.0),
    Setting::count("waves", "Waves", 10, 6, 40),
    Setting::length("depth", "Depth of the waves", 2.0, 1.0, 10.0),
    Setting::length("bolt", "Bolt hole", 6.0, 3.0, 40.0),
    Setting::length("head", "Width of the bolt head (0 for no pocket)", 10.0, 0.0, 60.0),
    Setting::length("head_depth", "Depth of the pocket for the head", 6.0, 1.0, 17.0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "wavy_knob",
    family: Family::Mechanical,
    name: "Wavy Knob",
    about: "A round knob with a wavy edge to grip it by, and a hole for a bolt with a pocket for its head.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The knob: its wavy outline, its bolt hole and the pocket for the head.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let (radius, waves, depth) = (values.get("diameter") / 2.0, values.count("waves"), values.get("depth"));
    let outline = waved_outline(radius, waves, depth);
    if let Some(hollow) = tightest_hollow(&outline) {
        if 2.0 * hollow < common.cutter() {
            return Err(MakerProblem::NarrowerThanCutter { what: "A dip of the knob", width: 2.0 * hollow });
        }
    }
    let centre = [radius, radius];
    let moved: Vec<P> = outline.iter().map(|p| [p[0] + centre[0], p[1] + centre[1]]).collect();
    let middle = KnobCentre::new(values.get("bolt"), values.get("head"), values.get("head_depth"));
    Ok(vec![middle.made(Piece::new("Knob", moved), centre, radius - depth, common)?])
}

/// The outline round the origin: a rim of this radius going in by `depth` and out again `waves` times.
fn waved_outline(radius: f64, waves: usize, depth: f64) -> Vec<P> {
    let count = waves * WAVE_STEPS;
    (0..count)
        .map(|k| {
            let angle = TAU * k as f64 / count as f64;
            let in_by = depth * (1.0 - (waves as f64 * angle).cos()) / 2.0;
            [(radius - in_by) * angle.cos(), (radius - in_by) * angle.sin()]
        })
        .collect()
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
        assert!(find("wavy_knob").is_some_and(|m| m.family == Family::Mechanical));
    }

    #[test]
    fn a_knob_of_10_waves_has_10_tops_at_the_radius_and_10_dips_a_depth_under_it() {
        let outline = waved_outline(30.0, 10, 2.0);
        let radius = |p: &P| p[0].hypot(p[1]);
        assert_eq!(outline.iter().filter(|p| (radius(p) - 30.0).abs() < 1e-9).count(), 10);
        assert_eq!(outline.iter().filter(|p| (radius(p) - 28.0).abs() < 1e-9).count(), 10);
        assert!(outline.iter().all(|p| radius(p) <= 30.0 + 1e-9 && radius(p) >= 28.0 - 1e-9));
    }

    #[test]
    fn the_knob_is_as_wide_as_asked_and_its_dips_are_no_tighter_than_the_cutter() {
        let knob = made(&[]).unwrap().remove(0);
        assert!(knob.size()[0] <= 60.0 + 1e-9 && knob.size()[0] > 59.0, "{:?}", knob.size());
        let hollow = tightest_hollow(knob.outline()).unwrap();
        assert!(hollow >= 3.0, "{hollow}");
    }

    #[test]
    fn waves_tighter_than_the_cutter_are_refused() {
        let refused = made(&[("waves", 40.0), ("depth", 10.0)]);
        assert!(matches!(refused, Err(MakerProblem::NarrowerThanCutter { what: "A dip of the knob", .. })), "{refused:?}");
    }

    #[test]
    fn the_bolt_hole_and_the_pocket_for_its_head_are_in_the_middle() {
        let knob = made(&[]).unwrap().remove(0);
        assert_eq!(knob.pockets().len(), 1);
        assert_eq!(knob.drills().len() + knob.cuts().len(), 1);
    }
}
