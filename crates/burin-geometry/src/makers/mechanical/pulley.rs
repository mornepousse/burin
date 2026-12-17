//! A pulley for a toothed belt: a disc of board with a groove for each tooth of the belt round its edge, and if asked
//! a plain flange for each side to keep the belt on. The grooves are cut in the board's plane: one narrower than the
//! cutter can't be cut, so it is refused. Belts with a coarse pitch go well with a big cutter; a fine one wants a
//! small one.

use super::cutter_reach::disc_is_clear;
use crate::geom::{circle, P};
use crate::makers::storage::holes::with_hole;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};
use std::f64::consts::TAU;

/// How far under the belt's pitch line the top of the pulley is, as a share of the pitch.
const PITCH_LINE_SHARE: f64 = 0.1;
/// How deep a groove is, as a share of the pitch.
const DEPTH_SHARE: f64 = 0.4;
/// How wide a groove is at its mouth and at its bottom, as a share of the pitch.
const MOUTH_SHARE: f64 = 0.68;
const BOTTOM_SHARE: f64 = 0.55;
/// How many straight lines the top between two grooves is drawn with.
const LAND_STEPS: usize = 4;
/// How much board is left between the axle hole and the bottom of the grooves, in mm.
const RIM_ROOM: f64 = 4.0;

/// The pulley's settings; lengths in mm. The pitch is the distance between two teeth of the belt. A flange rim of 0
/// leaves the flanges out.
const SETTINGS: &[Setting] = &[
    Setting::length("pitch", "Belt pitch (for coarse belts or small cutters)", 15.0, 10.0, 40.0),
    Setting::count("teeth", "Belt teeth round the pulley", 20, 12, 60),
    Setting::length("axle", "Axle hole", 10.0, 3.0, 100.0),
    Setting::length("rim", "Flange rim beyond the teeth", 5.0, 0.0, 40.0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "pulley",
    family: Family::Mechanical,
    name: "Toothed Pulley",
    about: "A pulley for a toothed belt of a coarse pitch, with a flange on each side if you want them.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The measures of the pulley, in mm: its top, the bottom of its grooves and the width of a groove at each.
struct Grooves {
    teeth: usize,
    top: f64,
    bottom: f64,
    mouth: f64,
    floor: f64,
}

impl Grooves {
    /// The grooves for a belt of this pitch going round this many teeth.
    fn new(pitch: f64, teeth: usize) -> Grooves {
        let pitch_radius = pitch * teeth as f64 / TAU;
        let top = pitch_radius - PITCH_LINE_SHARE * pitch;
        Grooves { teeth, top, bottom: top - DEPTH_SHARE * pitch, mouth: MOUTH_SHARE * pitch, floor: BOTTOM_SHARE * pitch }
    }

    /// The place a point `across` the groove and `deep` below the top is, for the groove pointing at `angle`.
    fn at(&self, angle: f64, across: f64, deep: f64) -> P {
        let radius = if deep == 0.0 { (self.top * self.top - across * across).max(0.0).sqrt() } else { self.top - deep };
        let (along, side) = ([angle.cos(), angle.sin()], [-angle.sin(), angle.cos()]);
        [along[0] * radius + side[0] * across, along[1] * radius + side[1] * across]
    }

    /// The outline round the middle, anticlockwise: each groove, then the top to the next.
    fn outline(&self) -> Vec<P> {
        let step = TAU / self.teeth as f64;
        let edge = (self.mouth / 2.0 / self.top).asin();
        let mut outline = Vec::new();
        for k in 0..self.teeth {
            let angle = step * k as f64;
            let depth = self.top - self.bottom;
            outline.push(self.at(angle, -self.mouth / 2.0, 0.0));
            outline.push(self.at(angle, -self.floor / 2.0, depth));
            outline.push(self.at(angle, self.floor / 2.0, depth));
            outline.push(self.at(angle, self.mouth / 2.0, 0.0));
            let (from, to) = (angle + edge, angle + step - edge);
            for part in 1..LAND_STEPS {
                let between = from + (to - from) * part as f64 / LAND_STEPS as f64;
                outline.push([self.top * between.cos(), self.top * between.sin()]);
            }
        }
        outline
    }

    /// Whether a cutter of this diameter gets down to the floor of a groove: a disc of its size resting on the floor
    /// touches neither side.
    fn cutter_reaches_the_floor(&self, cutter: f64) -> bool {
        let centre = [self.bottom + cutter / 2.0, 0.0];
        disc_is_clear(&self.outline(), centre, cutter / 2.0)
    }
}

/// The toothed disc, and the two flanges when asked.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let (pitch, axle, rim) = (values.get("pitch"), values.get("axle"), values.get("rim"));
    let grooves = Grooves::new(pitch, values.count("teeth"));
    if !grooves.cutter_reaches_the_floor(common.cutter()) {
        return Err(MakerProblem::NarrowerThanCutter { what: "A groove for a belt tooth", width: grooves.floor });
    }
    if axle / 2.0 + RIM_ROOM > grooves.bottom {
        return Err(MakerProblem::NoRoom { what: "The axle hole is too big for the pulley" });
    }
    let reach = grooves.top + rim;
    let middle = [reach, reach];
    let shifted: Vec<P> = grooves.outline().iter().map(|p| [p[0] + middle[0], p[1] + middle[1]]).collect();
    let mut pieces = vec![with_hole(Piece::new("Pulley", shifted), middle, axle, common)];
    if rim > 0.0 {
        let flange = with_hole(Piece::new("Flange", circle(middle, reach)), middle, axle, common);
        pieces.push(flange.copies(2));
    }
    Ok(pieces)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::makers::find;
    use std::f64::consts::PI;

    /// The pieces at the start but for these.
    fn made(changes: &[(&str, f64)], cutter: f64) -> Result<Vec<Piece>, MakerProblem> {
        let mut values = Values::starting(SETTINGS);
        for (key, v) in changes {
            values.set(SETTINGS.iter().find(|s| s.key() == *key).unwrap(), *v);
        }
        MAKER.pieces(&values, &Common::new(18.0, cutter, 0.1))
    }

    #[test]
    fn it_is_in_the_catalogue() {
        assert!(find("pulley").is_some_and(|m| m.family == Family::Mechanical));
    }

    #[test]
    fn the_pulley_has_a_groove_for_each_tooth_of_the_belt() {
        let pieces = made(&[("teeth", 20.0)], 6.0).unwrap();
        let pulley = pieces.iter().find(|p| p.name() == "Pulley").unwrap();
        let grooves = Grooves::new(15.0, 20);
        let middle = grooves.top + 5.0;
        let floor = |p: &&P| ((p[0] - middle).hypot(p[1] - middle) - grooves.bottom).abs() < 0.5 * grooves.floor;
        // Two corners at the floor of each groove, and none elsewhere.
        assert_eq!(pulley.outline().iter().filter(floor).count(), 2 * 20);
    }

    #[test]
    fn the_grooves_are_a_pitch_apart_on_the_belt_s_pitch_line() {
        let grooves = Grooves::new(15.0, 20);
        // The pitch line is round the pulley as far as 20 teeth of 15 mm.
        let pitch_radius = grooves.top + 0.1 * 15.0;
        assert!((pitch_radius * TAU - 20.0 * 15.0).abs() < 1e-9);
        assert!((grooves.top * 2.0 - 2.0 * (300.0 / PI / 2.0 - 1.5)).abs() < 1e-9);
    }

    #[test]
    fn the_flanges_come_in_twos_and_are_left_out_with_no_rim() {
        let pieces = made(&[], 6.0).unwrap();
        assert_eq!(pieces.iter().find(|p| p.name() == "Flange").map(Piece::count), Some(2));
        assert_eq!(made(&[("rim", 0.0)], 6.0).unwrap().len(), 1);
    }

    #[test]
    fn a_fine_pitch_is_refused_by_a_big_cutter() {
        assert!(made(&[("pitch", 10.0)], 6.0).is_ok());
        let refused = made(&[("pitch", 10.0)], 8.0);
        assert!(matches!(refused, Err(MakerProblem::NarrowerThanCutter { what: "A groove for a belt tooth", .. })), "{refused:?}");
    }
}
