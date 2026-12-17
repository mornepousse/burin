//! A round clock face for a clock movement behind it: a disc with a hole for the hands' axle, a ring, marks
//! for the minutes and the hours and the numbers engraved. Two legs stand out of the back, each held by a
//! tab through a slot in the disc, and reach down to the table.

use super::engraved_text::{engraved_at, ROMAN};
use crate::geom::{circle, P};
use crate::makers::storage::holes::with_hole;
use crate::makers::storage::slot::slot;
use crate::makers::storage::tabbed::{Side, Tabbed};
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};
use std::f64::consts::TAU;

/// How much room is left between the longest hand and the ring, in mm.
const HAND_ROOM: f64 = 2.0;
/// How many marks there are round the dial.
const MARKS: usize = 60;
/// How many of them are hours.
const HOURS: usize = 12;
/// How far a leg's slot is from the rim, and from the ring, in mm.
const RIM_ROOM: f64 = 4.0;
const RING_ROOM: f64 = 2.0;
/// How far from the middle of the dial a leg stands, as a share of its radius.
const LEG_SHARE: f64 = 0.3;
/// The shortest a leg's tab may be, in mm.
const TAB_LEAST: f64 = 12.0;
/// The size of a number, as a share of the radius of the ring.
const NUMBER_SHARE: f64 = 0.12;
/// How far the numbers are from the hour marks, in numbers' heights.
const NUMBER_GAP: f64 = 0.9;
/// The place of the choice with no numbers, and of the one with roman numerals.
const NO_NUMBERS: usize = 0;
const ROMAN_NUMBERS: usize = 2;

/// The clock's settings; lengths in mm.
const SETTINGS: &[Setting] = &[
    Setting::length("radius", "Radius of the clock", 100.0, 100.0, 300.0),
    Setting::length("hands", "Length of the longest hand", 70.0, 30.0, 280.0),
    Setting::length("axle", "Hole for the hands' axle", 8.0, 3.0, 20.0),
    Setting::length("hour_mark", "Length of an hour mark", 8.0, 3.0, 30.0),
    Setting::length("minute_mark", "Length of a minute mark", 4.0, 2.0, 15.0),
    Setting::choice("numbers", "Numbers", &["No numbers", "Arabic numbers", "Roman numbers"], 1),
    Setting::length("legs", "Depth of the legs", 50.0, 20.0, 150.0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "clock",
    family: Family::Home,
    name: "Clock",
    about: "A round face for a clock movement, with the marks and numbers engraved and two legs to stand it up.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The face and the leg, twice.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let radius = values.get("radius");
    let ring = values.get("hands") + HAND_ROOM;
    let marks = values.get("hour_mark").max(values.get("minute_mark"));
    if ring + marks + RIM_ROOM + RING_ROOM >= radius {
        return Err(MakerProblem::NoRoom { what: "The hands are too long for the clock" });
    }
    let middle = [radius, radius];
    let face = Piece::new("Face", circle(middle, radius));
    let face = with_hole(face, middle, values.get("axle"), common);
    let face = dial(face, middle, ring, values);
    let (leg, slots) = legs(values, ring, common)?;
    let face = slots.into_iter().fold(face, |piece, slot| piece.with_cut(slot));
    Ok(vec![face, leg.copies(2)])
}

/// The face with the ring, the marks and the numbers engraved.
fn dial(face: Piece, middle: P, ring: f64, values: &Values) -> Piece {
    let mut lines: Vec<Vec<P>> = Vec::new();
    let mut round = circle(middle, ring);
    round.push(round[0]);
    lines.push(round);
    for mark in 0..MARKS {
        let angle = TAU * mark as f64 / MARKS as f64;
        let length = if mark % (MARKS / HOURS) == 0 { values.get("hour_mark") } else { values.get("minute_mark") };
        lines.push(vec![at_angle(middle, ring, angle), at_angle(middle, ring - length, angle)]);
    }
    let engraved = lines.into_iter().fold(face, |piece, line| piece.with_engraving(line));
    let kind = values.count("numbers");
    if kind == NO_NUMBERS {
        return engraved;
    }
    let height = NUMBER_SHARE * ring;
    let at = ring - values.get("hour_mark") - NUMBER_GAP * height - height / 2.0;
    (1..=HOURS).fold(engraved, |piece, hour| {
        let text = if kind == ROMAN_NUMBERS { ROMAN[hour - 1].to_string() } else { hour.to_string() };
        engraved_at(piece, &text, height, at_angle(middle, at, TAU * hour as f64 / HOURS as f64))
    })
}

/// The point at this distance from `middle`, `angle` turned clockwise from straight up.
fn at_angle(middle: P, distance: f64, angle: f64) -> P {
    [middle[0] + distance * angle.sin(), middle[1] + distance * angle.cos()]
}

/// The leg and the slots in the face for the two legs, one each side of the bottom: a leg is a board that stands
/// on the table, its tab at the top going through the slot.
fn legs(values: &Values, ring: f64, common: &Common) -> Result<(Piece, Vec<Vec<P>>), MakerProblem> {
    let (t, radius) = (common.thickness(), values.get("radius"));
    let half = (t + common.play()) / 2.0;
    let off = LEG_SHARE * radius;
    // The slot is between the ring and the rim at its nearest and farthest corners.
    let top = -((ring + RING_ROOM).powi(2) - (off - half).powi(2)).max(0.0).sqrt();
    let bottom = -((radius - RIM_ROOM).powi(2) - (off + half).powi(2)).max(0.0).sqrt();
    let tab = top - bottom - common.play();
    if tab < TAB_LEAST {
        return Err(MakerProblem::NoRoom { what: "The legs don't fit between the dial and the rim" });
    }
    let below = bottom + radius;
    let body = Tabbed::new(values.get("legs"), below + tab).tab(Side::Left, below, below + tab, t);
    let leg = Piece::new("Leg", body.outline(common.relief()));
    let centre_y = radius + bottom + (tab + common.play()) / 2.0;
    let slots =
        [radius - off, radius + off].map(|x| slot([x, centre_y], [t + common.play(), tab + common.play()], common.relief())).to_vec();
    Ok((leg, slots))
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, named, size_of};
    use super::*;

    #[test]
    fn it_makes_a_round_face_and_two_legs() {
        let pieces = built(&MAKER, &[]).unwrap();
        assert_eq!(named(&pieces, "Face").cuts().len() + named(&pieces, "Face").drills().len(), 3);
        assert_eq!(named(&pieces, "Leg").count(), 2);
        let [wide, tall] = size_of(named(&pieces, "Face").outline());
        assert!((wide - 200.0).abs() < 1e-9 && (tall - 200.0).abs() < 1e-9);
    }

    #[test]
    fn the_dial_has_sixty_marks_twelve_of_them_hours() {
        let pieces = built(&MAKER, &[("numbers", 0.0), ("hour_mark", 10.0), ("minute_mark", 4.0)]).unwrap();
        let engraved = named(&pieces, "Face").engraved();
        let marks: Vec<&Vec<[f64; 2]>> = engraved.iter().filter(|line| line.len() == 2).collect();
        assert_eq!(marks.len(), 60);
        let length = |line: &&Vec<[f64; 2]>| (line[0][0] - line[1][0]).hypot(line[0][1] - line[1][1]);
        assert_eq!(marks.iter().filter(|line| (length(line) - 10.0).abs() < 1e-6).count(), 12);
        assert_eq!(marks.iter().filter(|line| (length(line) - 4.0).abs() < 1e-6).count(), 48);
    }

    #[test]
    fn numbers_are_engraved_only_when_asked_and_roman_ones_take_more_strokes() {
        let strokes = |numbers: f64| named(&built(&MAKER, &[("numbers", numbers)]).unwrap(), "Face").engraved().len();
        assert!(strokes(1.0) > strokes(0.0));
        assert!(strokes(2.0) > strokes(1.0));
    }

    #[test]
    fn a_leg_reaches_down_to_the_table() {
        let pieces = built(&MAKER, &[]).unwrap();
        let leg = size_of(named(&pieces, "Leg").outline());
        // As deep as asked, a board more for the tab; as tall as from the table to the top of the tab.
        assert!((leg[0] - (50.0 + 18.0)).abs() < 1e-9, "{leg:?}");
        assert!(leg[1] > 20.0 && leg[1] < 40.0, "{leg:?}");
    }

    #[test]
    fn hands_longer_than_the_clock_are_refused() {
        let refused = built(&MAKER, &[("hands", 100.0)]);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }
}
