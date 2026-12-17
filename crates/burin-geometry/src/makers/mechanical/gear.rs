//! A gear with straight teeth, and if asked a second one of the same tooth size to turn with it. The teeth are
//! cut in the board's plane: a space between two teeth narrower than the cutter can't be cut, so it is refused.

use super::gear_profile::GearProfile;
use crate::makers::storage::holes::with_hole;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// The choices of a second gear, in order.
const SECOND_GEARS: &[&str] = &["No second gear", "A mating gear"];
/// The place of the mating gear in [`SECOND_GEARS`].
const MATING: usize = 1;

/// How much board is left between the axle hole and the bottom of the teeth, in mm.
const RIM_ROOM: f64 = 4.0;

/// The gear's settings; lengths in mm. The tooth size is the pitch circle's diameter divided by the number of teeth,
/// so two gears with the same one turn together. Whether the cutter reaches the root of every space between teeth
/// is checked on the profile itself (see `GearProfile`): 6 is the smallest tooth size a cutter of 6 passes, for every
/// number of teeth from 10 to 60.
const SETTINGS: &[Setting] = &[
    Setting::length("module", "Tooth size (pitch diameter per tooth)", 6.0, 6.0, 14.0),
    Setting::count("teeth", "Teeth", 16, 10, 60),
    Setting::length("axle", "Axle hole", 10.0, 3.0, 100.0),
    Setting::choice("second", "Second gear", SECOND_GEARS, MATING),
    Setting::count("mate_teeth", "Teeth of the second gear", 24, 10, 60).only_when("second", MATING),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "gear",
    family: Family::Mechanical,
    name: "Gear",
    about: "A gear with straight teeth, and if you want a second one that turns with it. The teeth are cut flat in the board.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The gear, and the second gear when asked.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let (module, axle) = (values.get("module"), values.get("axle"));
    let mut pieces = vec![gear("Gear", values.count("teeth"), module, axle, common)?];
    if values.count("second") == MATING {
        pieces.push(gear("Mating Gear", values.count("mate_teeth"), module, axle, common)?);
    }
    Ok(pieces)
}

/// One gear: its teeth round an axle hole, refused when the cutter can't cut the spaces between its teeth or the
/// axle hole is too big for what is left of the gear.
fn gear(name: &'static str, teeth: usize, module: f64, axle: f64, common: &Common) -> Result<Piece, MakerProblem> {
    let profile = GearProfile::new(teeth, module, common.play());
    if profile.tip_half_angle() <= 0.0 || profile.root_gap_angle() <= 0.0 {
        return Err(MakerProblem::NoRoom { what: "The teeth are too big for so few of them" });
    }
    if !profile.cutter_reaches_the_roots(common.cutter()) {
        return Err(MakerProblem::NarrowerThanCutter { what: "A space between teeth", width: profile.root_gap() });
    }
    if axle / 2.0 + RIM_ROOM > profile.root_radius() {
        return Err(MakerProblem::NoRoom { what: "The axle hole is too big for the gear" });
    }
    let middle = [profile.tip_radius(), profile.tip_radius()];
    let toothed = Piece::new(name, profile.outline(middle));
    Ok(with_hole(toothed, middle, axle, common))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::makers::find;
    use std::f64::consts::TAU;

    fn common() -> Common {
        Common::new(18.0, 6.0, 0.1)
    }

    /// The pieces at the start but for these.
    fn made(changes: &[(&str, f64)]) -> Result<Vec<Piece>, MakerProblem> {
        let mut values = Values::starting(SETTINGS);
        for (key, v) in changes {
            values.set(SETTINGS.iter().find(|s| s.key() == *key).unwrap(), *v);
        }
        MAKER.pieces(&values, &common())
    }

    /// The angles, from the middle of the gear, of the points of its outline on the circle of its tips.
    fn tips(piece: &Piece, tip_radius: f64) -> Vec<f64> {
        let middle = [tip_radius, tip_radius];
        let mut found = Vec::new();
        for p in piece.outline() {
            let (dx, dy) = (p[0] - middle[0], p[1] - middle[1]);
            if (dx.hypot(dy) - tip_radius).abs() < 1e-9 {
                found.push(dy.atan2(dx).rem_euclid(TAU));
            }
        }
        found
    }

    #[test]
    fn it_is_in_the_catalogue() {
        assert!(find("gear").is_some_and(|m| m.family == Family::Mechanical));
    }

    #[test]
    fn it_makes_a_gear_and_one_to_turn_with_it() {
        let pieces = made(&[]).unwrap();
        let names: Vec<&str> = pieces.iter().map(Piece::name).collect();
        assert_eq!(names, ["Gear", "Mating Gear"]);
        assert_eq!(made(&[("second", 0.0)]).unwrap().len(), 1);
    }

    #[test]
    fn a_gear_of_20_teeth_has_20_teeth_a_pitch_apart() {
        let gear = made(&[("teeth", 20.0), ("second", 0.0)]).unwrap().remove(0);
        // 20 teeth of tooth size 6: the pitch circle is 120 mm across, the tips 132.
        assert_eq!(gear.size(), [132.0, 132.0]);
        let tips = tips(&gear, 66.0);
        // A tooth has a point at its middle on the tip circle, and two at the corners of its top: three each.
        assert_eq!(tips.len(), 20 * 3);
        let mut middles: Vec<f64> = tips.iter().copied().filter(|a| (a / (TAU / 20.0) - (a / (TAU / 20.0)).round()).abs() < 1e-6).collect();
        assert_eq!(middles.len(), 20);
        // The pitch measured on the piece: the pitch circle's radius times the angle from one tooth to the next.
        middles.sort_by(|a, b| a.total_cmp(b));
        for pair in middles.windows(2) {
            let pitch = 60.0 * (pair[1] - pair[0]);
            assert!((pitch - std::f64::consts::PI * 6.0).abs() < 1e-6, "{pitch}");
        }
    }

    #[test]
    fn the_second_gear_has_the_same_tooth_size_and_its_own_teeth() {
        let pieces = made(&[("teeth", 16.0), ("mate_teeth", 32.0)]).unwrap();
        assert_eq!(pieces[0].size(), [108.0, 108.0]);
        assert_eq!(pieces[1].size(), [204.0, 204.0]);
    }

    #[test]
    fn a_tooth_size_the_cutter_can_cut_the_spaces_with_is_made_and_a_smaller_one_is_refused() {
        assert!(made(&[("module", 6.0), ("teeth", 10.0)]).is_ok());
        let refused = MAKER.pieces(&Values::starting(SETTINGS), &Common::new(18.0, 12.0, 0.1));
        assert!(matches!(refused, Err(MakerProblem::NarrowerThanCutter { what: "A space between teeth", .. })), "{refused:?}");
    }

    #[test]
    fn an_axle_hole_too_big_for_the_gear_is_refused() {
        let refused = made(&[("teeth", 10.0), ("axle", 100.0)]);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }

    #[test]
    fn a_hole_of_the_cutter_s_size_is_drilled_and_a_bigger_one_cut() {
        let drilled = made(&[("axle", 6.0), ("second", 0.0)]).unwrap();
        assert_eq!((drilled[0].drills().len(), drilled[0].cuts().len()), (1, 0));
        let cut = made(&[("axle", 12.0), ("second", 0.0)]).unwrap();
        assert_eq!((cut[0].drills().len(), cut[0].cuts().len()), (0, 1));
    }
}
