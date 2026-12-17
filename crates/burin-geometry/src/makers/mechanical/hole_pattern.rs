//! A plate with a pattern of holes: a grid, a circle, or the four screws and round opening of a fan or a stepper motor.

use super::motor_frame::{Frame, FRAME_NAMES, USUAL_FRAME};
use crate::geom::{circle, P};
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};
use std::f64::consts::{PI, SQRT_2};

/// The patterns, in the order of the choice.
const PATTERNS: &[&str] = &["Grid", "Circle", "Fan", "Motor"];
/// The place of the grid in [`PATTERNS`].
const GRID: usize = 0;
/// The place of the circle in [`PATTERNS`].
const CIRCLE: usize = 1;
/// The place of the fan in [`PATTERNS`].
const FAN: usize = 2;
/// The place of the stepper motor in [`PATTERNS`].
const MOTOR: usize = 3;

/// How much wider than the cutter a hole must be to be cut round with it, in mm; a narrower one is
/// drilled.
const ROOM_TO_CUT: f64 = 0.1;

/// The plate's settings; lengths in mm. The hole diameter is that of the holes of the grid and the circle and
/// of the fan's screws; the motor's screws have the hole their frame gives. The others apply to their pattern only.
const SETTINGS: &[Setting] = &[
    Setting::length("width", "Width", 120.0, 60.0, 1200.0),
    Setting::length("height", "Height", 80.0, 60.0, 1200.0),
    Setting::length("margin", "Margin", 10.0, 0.0, 200.0),
    Setting::choice("pattern", "Pattern", PATTERNS, 0),
    Setting::length("hole", "Hole diameter", 5.0, 1.0, 100.0),
    Setting::count("columns", "Columns", 4, 1, 50).only_when("pattern", GRID),
    Setting::count("rows", "Rows", 3, 1, 50).only_when("pattern", GRID),
    Setting::count("around", "Holes in the circle", 6, 2, 72).only_when("pattern", CIRCLE),
    Setting::length("fan_spacing", "Fan screw spacing", 50.0, 10.0, 500.0).only_when("pattern", FAN),
    Setting::length("fan_opening", "Fan opening", 57.0, 10.0, 500.0).only_when("pattern", FAN),
    Setting::choice("motor", "Motor size", FRAME_NAMES, USUAL_FRAME).only_when("pattern", MOTOR),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "hole_pattern",
    family: Family::Mechanical,
    name: "Hole Pattern",
    about: "A plate with holes in a grid, in a circle, or to mount a fan or a stepper motor.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The plate, with the pattern of holes chosen.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let size = [values.get("width"), values.get("height")];
    let margin = values.get("margin");
    let inside = [size[0] - 2.0 * margin, size[1] - 2.0 * margin];
    let pattern = values.count("pattern");
    let hole = if pattern == MOTOR { Frame::chosen(values.count("motor")).screw_hole() } else { values.get("hole") };
    let mut plate = Piece::new("Plate", vec![[0.0, 0.0], [size[0], 0.0], size, [0.0, size[1]]]);
    let centre = [size[0] / 2.0, size[1] / 2.0];
    let spots = match pattern {
        CIRCLE => in_a_circle(centre, inside, hole, values.count("around"))?,
        FAN => {
            let (spots, opening) = for_a_fan(centre, inside, hole, values)?;
            plate = plate.with_cut(circle(centre, opening / 2.0));
            spots
        }
        MOTOR => {
            let (spots, opening) = for_a_motor(centre, inside, hole, values)?;
            plate = plate.with_cut(circle(centre, opening / 2.0));
            spots
        }
        _ => in_a_grid(margin, inside, hole, [values.count("columns"), values.count("rows")])?,
    };
    Ok(vec![spots.into_iter().fold(plate, |plate, at| with_hole(plate, at, hole, common))])
}

/// A hole cut round with the cutter when it is wide enough for it, drilled when not.
fn with_hole(plate: Piece, at: P, dia: f64, common: &Common) -> Piece {
    if dia > common.cutter() + ROOM_TO_CUT {
        plate.with_cut(circle(at, dia / 2.0))
    } else {
        plate.with_drill(at, dia)
    }
}

/// The centres of `counts` columns and rows of holes spread from one margin to the other.
fn in_a_grid(margin: f64, inside: [f64; 2], hole: f64, counts: [usize; 2]) -> Result<Vec<P>, MakerProblem> {
    let mut places = [Vec::new(), Vec::new()];
    for axis in 0..2 {
        let span = inside[axis] - hole;
        if span < 0.0 {
            return Err(MakerProblem::NoRoom { what: "The holes don't fit between the margins" });
        }
        let count = counts[axis].max(1);
        if count == 1 {
            places[axis].push(margin + inside[axis] / 2.0);
            continue;
        }
        let step = span / (count - 1) as f64;
        if step <= hole {
            return Err(MakerProblem::NoRoom { what: "Too many holes for the plate" });
        }
        places[axis].extend((0..count).map(|k| margin + hole / 2.0 + step * k as f64));
    }
    Ok(places[1].iter().flat_map(|y| places[0].iter().map(move |x| [*x, *y])).collect())
}

/// The centres of `count` holes in a circle round the middle, as wide as the margins let it be.
fn in_a_circle(centre: P, inside: [f64; 2], hole: f64, count: usize) -> Result<Vec<P>, MakerProblem> {
    let radius = (inside[0].min(inside[1]) - hole) / 2.0;
    if radius <= 0.0 {
        return Err(MakerProblem::NoRoom { what: "The holes don't fit between the margins" });
    }
    let count = count.max(1);
    if count > 1 && 2.0 * radius * (PI / count as f64).sin() <= hole {
        return Err(MakerProblem::NoRoom { what: "Too many holes for the plate" });
    }
    Ok((0..count)
        .map(|k| {
            let angle = 2.0 * PI * k as f64 / count as f64;
            [centre[0] + radius * angle.cos(), centre[1] + radius * angle.sin()]
        })
        .collect())
}

/// The centres of a fan's four screws, at the corners of a square round the middle, and the
/// diameter of its opening.
fn for_a_fan(centre: P, inside: [f64; 2], hole: f64, values: &Values) -> Result<(Vec<P>, f64), MakerProblem> {
    let (spacing, opening) = (values.get("fan_spacing"), values.get("fan_opening"));
    let complaints = ["The fan doesn't fit between the margins", "The fan's screws run into its opening"];
    four_screws_round_an_opening(centre, inside, hole, [spacing, opening], complaints)
}

/// The centres of a stepper motor's four screws, at the corners of the square its frame gives, and the diameter of
/// the opening for its boss.
fn for_a_motor(centre: P, inside: [f64; 2], hole: f64, values: &Values) -> Result<(Vec<P>, f64), MakerProblem> {
    let frame = Frame::chosen(values.count("motor"));
    let complaints = ["The motor doesn't fit between the margins", "The motor's screws run into its opening"];
    four_screws_round_an_opening(centre, inside, hole, [frame.spacing(), frame.opening()], complaints)
}

/// The centres of four screws `spacing` apart at the corners of a square round the middle, and the diameter of
/// the round opening between them; refused with the first sentence when they don't fit between the margins, and with
/// the second when a screw runs into the opening.
fn four_screws_round_an_opening(
    centre: P,
    inside: [f64; 2],
    hole: f64,
    [spacing, opening]: [f64; 2],
    [too_big, too_close]: [&'static str; 2],
) -> Result<(Vec<P>, f64), MakerProblem> {
    if (spacing + hole).max(opening) > inside[0].min(inside[1]) {
        return Err(MakerProblem::NoRoom { what: too_big });
    }
    if (opening + hole) / 2.0 >= spacing / SQRT_2 {
        return Err(MakerProblem::NoRoom { what: too_close });
    }
    let half = spacing / 2.0;
    let corners = [[-half, -half], [half, -half], [half, half], [-half, half]];
    Ok((corners.iter().map(|[x, y]| [centre[0] + x, centre[1] + y]).collect(), opening))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::makers::find;

    /// The values at their start but for these.
    fn values(changes: &[(&str, f64)]) -> Values {
        let mut values = Values::starting(SETTINGS);
        for (key, v) in changes {
            let setting = SETTINGS.iter().find(|s| s.key() == *key).unwrap();
            values.set(setting, *v);
        }
        values
    }

    fn made(pattern: usize, hole: f64, changes: &[(&str, f64)]) -> Piece {
        let mut all = vec![("pattern", pattern as f64), ("hole", hole)];
        all.extend_from_slice(changes);
        let pieces = MAKER.pieces(&values(&all), &Common::new(18.0, 6.0, 0.1)).unwrap();
        assert_eq!(pieces.len(), 1);
        pieces.into_iter().next().unwrap()
    }

    fn size_of(points: &[[f64; 2]]) -> [f64; 2] {
        let low = |axis: usize| points.iter().map(|p| p[axis]).fold(f64::MAX, f64::min);
        let high = |axis: usize| points.iter().map(|p| p[axis]).fold(f64::MIN, f64::max);
        [high(0) - low(0), high(1) - low(1)]
    }

    fn centre_of(points: &[[f64; 2]]) -> [f64; 2] {
        let n = points.len() as f64;
        [points.iter().map(|p| p[0]).sum::<f64>() / n, points.iter().map(|p| p[1]).sum::<f64>() / n]
    }

    #[test]
    fn it_is_in_the_catalogue() {
        assert!(find("hole_pattern").is_some_and(|m| m.family == Family::Mechanical));
    }

    #[test]
    fn holes_narrower_than_the_cutter_are_drilled() {
        let plate = made(0, 5.0, &[]);
        assert_eq!(plate.size(), [120.0, 80.0]);
        assert_eq!(plate.drills().len(), 12);
        assert!(plate.cuts().is_empty());
        assert!(plate.drills().iter().all(|(_, dia)| *dia == 5.0));
    }

    #[test]
    fn holes_wider_than_the_cutter_are_cut() {
        let plate = made(0, 8.0, &[]);
        assert_eq!(plate.cuts().len(), 12);
        assert!(plate.drills().is_empty());
    }

    #[test]
    fn the_grid_keeps_to_the_margin() {
        let plate = made(0, 5.0, &[]);
        for ([x, y], dia) in plate.drills() {
            assert!(*x - dia / 2.0 >= 10.0 - 1e-9 && *x + dia / 2.0 <= 110.0 + 1e-9, "{x}");
            assert!(*y - dia / 2.0 >= 10.0 - 1e-9 && *y + dia / 2.0 <= 70.0 + 1e-9, "{y}");
        }
    }

    #[test]
    fn a_circle_of_holes_is_at_one_distance_from_the_centre() {
        let plate = made(1, 5.0, &[]);
        assert_eq!(plate.drills().len(), 6);
        let distances: Vec<f64> = plate.drills().iter().map(|([x, y], _)| (x - 60.0).hypot(y - 40.0)).collect();
        assert!(distances[0] > 1.0);
        assert!(distances.iter().all(|d| (d - distances[0]).abs() < 1e-9), "{distances:?}");
    }

    #[test]
    fn a_fan_has_four_screws_and_an_opening() {
        let plate = made(2, 5.0, &[]);
        assert_eq!(plate.drills().len(), 4);
        assert_eq!(plate.cuts().len(), 1);
        let opening = &plate.cuts()[0];
        let centre = centre_of(opening);
        assert!((centre[0] - 60.0).abs() < 1e-6 && (centre[1] - 40.0).abs() < 1e-6);
        let corners: Vec<[f64; 2]> = plate.drills().iter().map(|(at, _)| [(at[0] - 60.0).abs(), (at[1] - 40.0).abs()]).collect();
        assert!(corners.iter().all(|c| (c[0] - 25.0).abs() < 1e-9 && (c[1] - 25.0).abs() < 1e-9), "{corners:?}");
    }

    #[test]
    fn a_stepper_motor_has_four_screws_at_the_frame_s_spacing_and_an_opening_for_its_boss() {
        let plate = made(3, 3.4, &[]);
        assert_eq!(plate.drills().len(), 4);
        let corners: Vec<[f64; 2]> = plate.drills().iter().map(|(at, _)| [(at[0] - 60.0).abs(), (at[1] - 40.0).abs()]).collect();
        assert!(corners.iter().all(|c| (c[0] - 15.5).abs() < 1e-9 && (c[1] - 15.5).abs() < 1e-9), "{corners:?}");
        assert_eq!(plate.cuts().len(), 1);
        let opening = size_of(&plate.cuts()[0]);
        assert!((opening[0] - 23.0).abs() < 0.01, "{opening:?}");
    }

    #[test]
    fn the_motor_pattern_drills_each_frames_own_screw_hole_whatever_the_hole_setting_says() {
        for (motor, screw_hole) in [(0.0, 2.7), (1.0, 3.4), (2.0, 3.4), (3.0, 5.2)] {
            let plate = made(3, 5.0, &[("motor", motor)]);
            assert_eq!(plate.drills().len() + plate.cuts().len() - 1, 4);
            let holes: Vec<f64> = plate.drills().iter().map(|(_, dia)| *dia).collect();
            assert!(holes.iter().all(|dia| (*dia - screw_hole).abs() < 1e-9), "motor {motor}: {holes:?}");
        }
    }

    #[test]
    fn the_hole_setting_still_sets_the_fan_screws_and_the_grid_holes() {
        assert!(made(2, 4.0, &[]).drills().iter().all(|(_, dia)| *dia == 4.0));
        assert!(made(0, 4.0, &[]).drills().iter().all(|(_, dia)| *dia == 4.0));
    }

    #[test]
    fn a_bigger_frame_has_its_screws_farther_apart() {
        let (small, big) = (made(3, 3.4, &[("motor", 0.0)]), made(3, 3.4, &[("motor", 3.0)]));
        let reach = |plate: &Piece| plate.drills().iter().map(|(at, _)| (at[0] - 60.0).abs()).fold(0.0, f64::max);
        assert!((reach(&small) - 11.5).abs() < 1e-9 && (reach(&big) - 23.55).abs() < 1e-9);
    }

    #[test]
    fn a_motor_bigger_than_the_plate_is_refused() {
        let values = values(&[("pattern", 3.0), ("width", 50.0), ("motor", 3.0)]);
        assert!(matches!(MAKER.pieces(&values, &Common::new(18.0, 6.0, 0.1)), Err(MakerProblem::NoRoom { .. })));
    }

    #[test]
    fn a_fan_bigger_than_the_plate_is_refused() {
        let values = values(&[("pattern", 2.0), ("fan_spacing", 105.0), ("fan_opening", 114.0)]);
        assert!(matches!(MAKER.pieces(&values, &Common::new(18.0, 6.0, 0.1)), Err(MakerProblem::NoRoom { .. })));
    }

    #[test]
    fn too_many_holes_are_refused() {
        let values = values(&[("columns", 50.0)]);
        assert!(matches!(MAKER.pieces(&values, &Common::new(18.0, 6.0, 0.1)), Err(MakerProblem::NoRoom { .. })));
    }
}
