//! A spool: two discs, the flanges, and between them a many-sided barrel made of boards on edge. Each barrel
//! board has a tab at each end that goes through a slot in a flange, square to its side of the barrel.

use crate::geom::{circle, P};
use crate::makers::joints::narrowest_finger;
use crate::makers::storage::holes::with_hole;
use crate::makers::storage::slot::slot;
use crate::makers::storage::tabbed::{Side, Tabbed};
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};
use std::f64::consts::{PI, TAU};

/// How much board is left between the axle hole and the slots, and between the slots and the rim, in mm.
const AXLE_ROOM: f64 = 6.0;
const RIM_ROOM: f64 = 4.0;
/// How much of a barrel board's width its tab takes.
const TAB_SHARE: f64 = 0.5;

/// The spool's settings; lengths in mm. The inner diameter is across the corners of the barrel.
const SETTINGS: &[Setting] = &[
    Setting::length("outer", "Diameter of the flanges", 200.0, 130.0, 600.0),
    Setting::length("inner", "Diameter of the barrel", 80.0, 70.0, 300.0),
    Setting::length("axle", "Diameter of the axle hole", 40.0, 8.0, 200.0),
    Setting::length("height", "Space between the flanges", 100.0, 30.0, 400.0),
    Setting::count("sides", "Sides of the barrel", 8, 5, 12),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "spool",
    family: Family::Home,
    name: "Spool",
    about: "A spool for thread, wire or cable: two round flanges and a barrel of boards, each held by tabs through slots.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The two flanges and the boards of the barrel.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let t = common.thickness();
    let (outer, inner, axle, height) = (values.get("outer") / 2.0, values.get("inner") / 2.0, values.get("axle"), values.get("height"));
    let sides = values.count("sides");
    let apothem = inner * (PI / sides as f64).cos();
    let board = 2.0 * inner * (PI / sides as f64).sin();
    let tab = board * TAB_SHARE;
    let farthest = ((apothem + t + common.play() / 2.0).powi(2) + ((tab + common.play()) / 2.0).powi(2)).sqrt();
    if tab + common.play() < narrowest_finger(common) {
        return Err(MakerProblem::NarrowerThanCutter { what: "A tab of the barrel", width: tab });
    }
    if axle / 2.0 + AXLE_ROOM > apothem - common.play() / 2.0 {
        return Err(MakerProblem::NoRoom { what: "The axle hole is too big for the barrel" });
    }
    if farthest + RIM_ROOM > outer {
        return Err(MakerProblem::NoRoom { what: "The flanges are too small for the barrel" });
    }
    let middle = [outer, outer];
    let mut flange = with_hole(Piece::new("Flange", circle(middle, outer)), middle, axle, common);
    for k in 0..sides {
        let angle = TAU * k as f64 / sides as f64;
        flange = flange.with_cut(slot_at(middle, apothem + t / 2.0, angle, [tab + common.play(), t + common.play()], common));
    }
    let barrel = Tabbed::new(board, height).tab(Side::Top, (board - tab) / 2.0, (board + tab) / 2.0, t).tab(
        Side::Bottom,
        (board - tab) / 2.0,
        (board + tab) / 2.0,
        t,
    );
    let board = Piece::new("Barrel Board", barrel.outline(common.relief()));
    Ok(vec![flange.copies(2), board.copies(sides)])
}

/// A slot of this size (along the side of the barrel, and across it), `radial` from `middle` towards `angle`
/// turned clockwise from straight up: the slot drawn square, then turned.
fn slot_at(middle: P, radial: f64, angle: f64, size: [f64; 2], common: &Common) -> Vec<P> {
    let square = slot([0.0, 0.0], size, common.relief());
    let (outward, along) = ([angle.sin(), angle.cos()], [angle.cos(), -angle.sin()]);
    square
        .iter()
        .map(|p| [middle[0] + along[0] * p[0] + outward[0] * (radial + p[1]), middle[1] + along[1] * p[0] + outward[1] * (radial + p[1])])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, named, size_of};
    use super::*;

    #[test]
    fn it_makes_two_flanges_and_a_board_for_each_side() {
        let pieces = built(&MAKER, &[("sides", 6.0)]).unwrap();
        assert_eq!(named(&pieces, "Flange").count(), 2);
        assert_eq!(named(&pieces, "Barrel Board").count(), 6);
    }

    #[test]
    fn a_flange_has_a_slot_for_each_board_and_the_hole_for_the_axle() {
        let pieces = built(&MAKER, &[("sides", 10.0), ("outer", 250.0)]).unwrap();
        assert_eq!(named(&pieces, "Flange").cuts().len(), 10 + 1);
        assert_eq!(size_of(named(&pieces, "Flange").outline()), [250.0, 250.0]);
    }

    #[test]
    fn a_board_is_as_wide_as_a_side_of_the_barrel_and_as_long_as_the_space_between_the_flanges() {
        let pieces = built(&MAKER, &[("inner", 100.0), ("sides", 8.0), ("height", 120.0)]).unwrap();
        let [wide, long] = size_of(named(&pieces, "Barrel Board").outline());
        let side = 2.0 * 50.0 * (PI / 8.0).sin();
        assert!((wide - side).abs() < 1e-9, "{wide} {side}");
        assert!((long - (120.0 + 36.0)).abs() < 1e-9, "{long}");
    }

    #[test]
    fn the_slots_are_the_same_distance_from_the_middle_all_round() {
        let pieces = built(&MAKER, &[]).unwrap();
        let flange = named(&pieces, "Flange");
        let middle = 100.0;
        let distances: Vec<f64> = flange
            .cuts()
            .iter()
            .filter(|cut| size_of(cut)[0] < 40.0)
            .map(|cut| {
                let centre =
                    [cut.iter().map(|p| p[0]).sum::<f64>() / cut.len() as f64, cut.iter().map(|p| p[1]).sum::<f64>() / cut.len() as f64];
                (centre[0] - middle).hypot(centre[1] - middle)
            })
            .collect();
        assert_eq!(distances.len(), 8);
        for d in &distances {
            assert!((d - distances[0]).abs() < 1e-6, "{distances:?}");
        }
    }

    #[test]
    fn an_axle_hole_too_big_for_the_barrel_is_refused() {
        let refused = built(&MAKER, &[("axle", 100.0)]);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }
}
