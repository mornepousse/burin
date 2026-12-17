//! A feeder for fat balls: a floor with a low rail, a ceiling with a round opening to fill it, and a flat roof
//! that sits on the ceiling. Four poles, which are round rods bought apart, stand in blind holes of the floor
//! and the ceiling, so the floor, the poles and the ceiling are one body once glued. A round plug under the
//! roof goes into the opening and keeps the roof in place. A cord hangs the feeder from two holes in the
//! ceiling's rim, each under a hole of the roof: the cord runs down through the roof and the ceiling, under
//! the ceiling and up again, so it lifts the body and the roof stays between its two ends.

use super::carcass::Carcass;
use super::plates::rectangle;
use crate::geom::{circle, P};
use crate::makers::joints::jointed;
use crate::makers::storage::holes::with_hole;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};
use std::f64::consts::SQRT_2;

/// How much wider than the ball the opening in the ceiling is, in mm.
const OPENING_ROOM: f64 = 5.0;
/// The room between the opening and a pole, in mm.
const POLE_ROOM: f64 = 9.0;
/// How much wider than a pole its blind hole is, in mm.
const POLE_PLAY: f64 = 0.4;
/// How far the ceiling reaches beyond the poles, in mm.
const CEILING_RIM: f64 = 14.0;
/// How much board is left between the rail and a pole's hole on the floor, in mm.
const RAIL_ROOM: f64 = 3.0;
/// How much smaller than the opening the plug is across, in mm.
const PLUG_PLAY: f64 = 2.0;
/// The board left between a hanging hole and the opening or the edge of the ceiling, in mm.
const HOLE_ROOM: f64 = 4.0;
/// How deep a pole's hole goes, as a share of the board.
const POLE_DEPTH_SHARE: f64 = 0.5;

/// The feeder's settings; lengths in mm.
const SETTINGS: &[Setting] = &[
    Setting::length("ball", "Diameter of a fat ball", 75.0, 40.0, 120.0),
    Setting::length("pole", "Diameter of a pole", 8.0, 6.0, 20.0),
    Setting::length("rail", "Width of the balcony", 25.0, 22.0, 60.0),
    Setting::length("rail_height", "Height of the rail", 80.0, 70.0, 160.0),
    Setting::length("overhang", "Roof overhang", 25.0, 5.0, 80.0),
    Setting::length("drain", "Drain hole in the floor", 5.0, 0.0, 20.0),
    Setting::length("hook", "Hanging holes", 6.0, 3.0, 12.0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "fat_ball_feeder",
    family: Family::Home,
    name: "Fat Ball Feeder",
    about: "A feeder for fat balls with four poles, a rail round the floor and a flat roof that lifts off to fill it; hung by a cord through two holes in the ceiling.",
    settings: SETTINGS,
    joints: Joints::Fingers,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The sizes worked out from the settings: where the poles stand and how big the plates are.
struct Plan {
    /// How far a pole's middle is from the middle of the feeder, along each axis.
    pole_at: f64,
    floor: f64,
    ceiling: f64,
    opening: f64,
    roof: f64,
}

impl Plan {
    fn of(values: &Values) -> Plan {
        let (ball, pole) = (values.get("ball"), values.get("pole"));
        let opening = ball + OPENING_ROOM;
        // The poles are on the diagonals, so each is POLE_ROOM from the opening along its own.
        let pole_at = (opening / 2.0 + POLE_ROOM + pole / 2.0) / SQRT_2;
        let poles = 2.0 * pole_at + pole;
        let floor = poles + 2.0 * values.get("rail");
        let ceiling = (poles + 2.0 * CEILING_RIM).max(opening + 4.0 * CEILING_RIM);
        let roof = floor.max(ceiling) + 2.0 * values.get("overhang");
        Plan { pole_at, floor, ceiling, opening, roof }
    }

    /// The two places of the hanging holes on a plate `size` across: on the middle line, half way between the
    /// opening and the edge of the ceiling, one each side. The ceiling's rim is wide enough for them.
    fn hanging_places(&self, size: f64) -> [P; 2] {
        let from_middle = (self.opening / 2.0 + self.ceiling / 2.0) / 2.0;
        [[size / 2.0 - from_middle, size / 2.0], [size / 2.0 + from_middle, size / 2.0]]
    }

    /// The four places of the poles on a plate `size` across.
    fn poles(&self, size: f64) -> [P; 4] {
        let (low, high) = (size / 2.0 - self.pole_at, size / 2.0 + self.pole_at);
        [[low, low], [high, low], [high, high], [low, high]]
    }
}

/// The floor and its four rails, the ceiling, the roof and its plug.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let t = common.thickness();
    if values.get("rail") < t + RAIL_ROOM {
        return Err(MakerProblem::NoRoom { what: "The balcony is too narrow for the rail and the poles" });
    }
    let plan = Plan::of(values);
    let hang = values.get("hook");
    let rim = (plan.ceiling - plan.opening) / 4.0;
    if rim < hang / 2.0 + HOLE_ROOM {
        return Err(MakerProblem::NoRoom { what: "The ceiling's rim is too narrow for the hanging holes" });
    }
    let carcass = Carcass::new([plan.floor, plan.floor, values.get("rail_height")], true, common)?;
    let hole = values.get("pole") + POLE_PLAY;
    let drain = values.get("drain");
    let mut floor = with_poles(jointed("Floor", &carcass.floor(), common), plan.poles(plan.floor), hole, common);
    if drain > 0.0 {
        floor = with_hole(floor, [plan.floor / 2.0, plan.floor / 2.0], drain, common);
    }
    let ceiling = Piece::new("Ceiling", rectangle(plan.ceiling, plan.ceiling));
    let centre = [plan.ceiling / 2.0, plan.ceiling / 2.0];
    let ceiling = with_hole(with_poles(ceiling, plan.poles(plan.ceiling), hole, common), centre, plan.opening, common);
    let hook = values.get("hook");
    let ceiling = plan.hanging_places(plan.ceiling).iter().fold(ceiling, |piece, at| with_hole(piece, *at, hook, common));
    let roof = Piece::new("Roof", rectangle(plan.roof, plan.roof));
    let roof = plan.hanging_places(plan.roof).iter().fold(roof, |piece, at| with_hole(piece, *at, hook, common));
    let plug = Piece::new("Plug", circle([plan.opening / 2.0, plan.opening / 2.0], plan.opening / 2.0 - PLUG_PLAY));
    let rails = [jointed("Rail", &carcass.wall(), common).copies(2), jointed("Rail End", &carcass.side(), common).copies(2)];
    let mut pieces = vec![floor, ceiling, roof, plug];
    pieces.extend(rails);
    Ok(pieces)
}

/// The plate with a blind hole at each place for the end of a pole.
fn with_poles(plate: Piece, places: [P; 4], hole: f64, common: &Common) -> Piece {
    let depth = common.thickness() * POLE_DEPTH_SHARE;
    places.iter().fold(plate, |piece, at| piece.with_pocket(circle(*at, hole / 2.0), depth))
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, named, size_of};
    use super::*;

    #[test]
    fn it_makes_a_floor_a_ceiling_a_roof_a_plug_and_four_rails() {
        let pieces = built(&MAKER, &[]).unwrap();
        let names: Vec<_> = pieces.iter().map(Piece::name).collect();
        assert_eq!(names, ["Floor", "Ceiling", "Roof", "Plug", "Rail", "Rail End"]);
        assert_eq!(named(&pieces, "Rail").count() + named(&pieces, "Rail End").count(), 4);
    }

    #[test]
    fn the_floor_and_the_ceiling_have_a_blind_hole_for_each_of_four_poles() {
        let pieces = built(&MAKER, &[]).unwrap();
        assert_eq!(named(&pieces, "Floor").pockets().len(), 4);
        assert_eq!(named(&pieces, "Ceiling").pockets().len(), 4);
        for (_, depth) in named(&pieces, "Floor").pockets() {
            assert_eq!(*depth, 9.0);
        }
    }

    #[test]
    fn the_opening_in_the_ceiling_is_wider_than_a_ball() {
        let pieces = built(&MAKER, &[("ball", 80.0)]).unwrap();
        let [wide, _] = size_of(&named(&pieces, "Ceiling").cuts()[0]);
        assert!((wide - 85.0).abs() < 0.1, "{wide}");
    }

    #[test]
    fn the_plug_goes_into_the_opening() {
        let pieces = built(&MAKER, &[]).unwrap();
        let plug = size_of(named(&pieces, "Plug").outline());
        let opening = size_of(&named(&pieces, "Ceiling").cuts()[0]);
        assert!(plug[0] < opening[0] && plug[1] < opening[1], "{plug:?} {opening:?}");
    }

    #[test]
    fn no_drain_hole_asked_leaves_the_floor_whole() {
        let with = named(&built(&MAKER, &[]).unwrap(), "Floor").drills().len();
        let without = named(&built(&MAKER, &[("drain", 0.0)]).unwrap(), "Floor").drills().len();
        assert_eq!((with, without), (1, 0));
    }

    #[test]
    fn a_balcony_narrower_than_the_rail_is_refused() {
        let board = Common::new(30.0, 6.0, 0.2);
        let values = Values::starting(SETTINGS);
        assert!(matches!(MAKER.pieces(&values, &board), Err(MakerProblem::NoRoom { .. })));
    }

    #[test]
    fn the_feeder_hangs_from_two_holes_of_the_ceiling_with_a_hole_of_the_roof_above_each() {
        let pieces = built(&MAKER, &[]).unwrap();
        let holes = |name: &str| -> Vec<P> {
            let piece = named(&pieces, name);
            let mut places: Vec<P> = piece.drills().iter().map(|(at, _)| *at).collect();
            let cut_middles = piece.cuts().iter().skip(1).map(|c| {
                let (low, high) = super::super::made::bounds(c);
                [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0]
            });
            places.extend(cut_middles);
            places
        };
        let ceiling = holes("Ceiling");
        assert_eq!(ceiling.len(), 2, "{ceiling:?}");
        let ceiling_size = size_of(named(&pieces, "Ceiling").outline());
        let roof_size = size_of(named(&pieces, "Roof").outline());
        let roof = holes("Roof");
        assert_eq!(roof.len(), 2, "{roof:?}");
        // Each roof hole is straight above a ceiling hole: both pieces are centred on the same axis.
        for (above, below) in roof.iter().zip(&ceiling) {
            let (dx, dy) = (
                (above[0] - roof_size[0] / 2.0) - (below[0] - ceiling_size[0] / 2.0),
                above[1] - roof_size[1] / 2.0 - (below[1] - ceiling_size[1] / 2.0),
            );
            assert!(dx.abs() < 1e-6 && dy.abs() < 1e-6, "{above:?} {below:?}");
        }
        // The ceiling is held by the four poles in its blind holes, which are held by the floor's.
        assert_eq!(named(&pieces, "Ceiling").pockets().len(), 4);
        assert_eq!(named(&pieces, "Floor").pockets().len(), 4);
    }

    #[test]
    fn the_plug_has_no_hole_and_the_roof_hangs_on_nothing() {
        let pieces = built(&MAKER, &[]).unwrap();
        assert!(named(&pieces, "Plug").drills().is_empty() && named(&pieces, "Plug").cuts().is_empty());
    }

    #[test]
    fn the_hanging_holes_are_clear_of_the_opening_and_of_the_edge() {
        let pieces = built(&MAKER, &[("hook", 12.0)]).unwrap();
        let ceiling = named(&pieces, "Ceiling");
        let (low, high) = super::super::made::bounds(&ceiling.cuts()[0]);
        for cut in ceiling.cuts().iter().skip(1) {
            let (hole_low, hole_high) = super::super::made::bounds(cut);
            let far_side = hole_low[0] >= high[0] || hole_high[0] <= low[0];
            assert!(far_side, "the hole runs into the opening");
        }
    }
}
