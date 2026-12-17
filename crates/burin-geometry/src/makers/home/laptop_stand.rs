//! A stand that tilts a laptop: two sides, each one flat profile whose top slopes up from a lip at the front,
//! and two braces that hold them apart: the tab at each end of a brace goes through a slot in a side, and a shoulder
//! above the tab stops the brace against the inner face of the side.

use crate::boxes::outline::finished;
use crate::geom::P;
use crate::makers::storage::slot::slot;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// How much board is left between a brace's slot and the edge of the side, in mm.
const EDGE: f64 = 6.0;
/// The shortest a brace may be, in mm.
const BRACE_LEAST: f64 = 10.0;
/// How much taller a brace is than its tabs, above them: the shoulder that stops it against a side, in mm.
const SHOULDER: f64 = 4.0;
/// Where the two braces stand along the slope, as shares of its length from the front.
const BRACES_AT: [f64; 2] = [0.45, 0.9];

/// The stand's settings; lengths in mm. The depth is the laptop's, along the slope it lies on.
const SETTINGS: &[Setting] = &[
    Setting::length("depth", "Depth of the laptop", 250.0, 200.0, 450.0),
    Setting::length("laptop", "Thickness of the laptop", 10.0, 4.0, 40.0),
    Setting::angle("tilt", "Tilt of the keyboard", 15.0, 10.0, 35.0),
    Setting::length("front", "Height at the front", 15.0, 10.0, 60.0),
    Setting::length("lip", "Width of the lip", 12.0, 8.0, 40.0),
    Setting::length("width", "Width of the stand", 300.0, 150.0, 800.0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "laptop_stand",
    family: Family::Home,
    name: "Laptop Stand",
    about: "A stand that tilts a laptop on two sloping sides with a lip at the front, held apart by two braces.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The profile a side has: where the slope starts and ends, and how high it is there.
struct Profile {
    lip: f64,
    front: f64,
    slope: f64,
    end: f64,
    laptop: f64,
}

impl Profile {
    fn of(values: &Values) -> Profile {
        let tilt = values.get("tilt").to_radians();
        let lip = values.get("lip");
        Profile {
            lip,
            front: values.get("front"),
            slope: tilt.tan(),
            end: lip + values.get("depth") * tilt.cos(),
            laptop: values.get("laptop"),
        }
    }

    /// How high the slope is at this distance from the front of the side.
    fn height_at(&self, x: f64) -> f64 {
        self.front + (x - self.lip) * self.slope
    }

    /// The outline: the floor, the back, the slope, the lip that stops the laptop and the front.
    fn outline(&self, relief: f64) -> Vec<P> {
        let (lip, front) = (self.lip, self.front);
        let points = vec![
            [0.0, 0.0],
            [self.end, 0.0],
            [self.end, self.height_at(self.end)],
            [lip, front],
            [lip, front + self.laptop],
            [0.0, front + self.laptop],
        ];
        finished(&points, relief)
    }
}

/// The two sides, with a slot for each brace, and the brace twice.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let t = common.thickness();
    let profile = Profile::of(values);
    let half = (t + common.play()) / 2.0;
    let span = profile.end - profile.lip;
    let places: Vec<f64> = BRACES_AT.iter().map(|share| profile.lip + share * span).collect();
    let brace = profile.height_at(places[0] - half) - 3.0 * EDGE;
    if brace < BRACE_LEAST || places[1] + half + EDGE > profile.end {
        return Err(MakerProblem::NoRoom { what: "The sides are too low for the braces" });
    }
    let tab = brace - SHOULDER;
    let mut side = Piece::new("Side", profile.outline(common.relief()));
    for at in places {
        side = side.with_cut(slot([at, EDGE + common.play() / 2.0 + tab / 2.0], [t + common.play(), tab + common.play()], common.relief()));
    }
    let width = values.get("width");
    Ok(vec![side.copies(2), braced(width, brace, tab, common).copies(2)])
}

/// A brace as long as the stand is wide: a body of `brace` tall between the sides and, at each end, a tab of
/// the board's thickness and `tab` tall that goes through a side, flush with its outside. The body stands
/// a shoulder taller than the tabs, so it stops against the sides.
fn braced(width: f64, brace: f64, tab: f64, common: &Common) -> Piece {
    let t = common.thickness();
    let outline = vec![[0.0, 0.0], [width, 0.0], [width, tab], [width - t, tab], [width - t, brace], [t, brace], [t, tab], [0.0, tab]];
    Piece::new("Brace", finished(&outline, common.relief()))
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, named, size_of};
    use super::*;

    #[test]
    fn it_makes_two_sides_with_a_slot_for_each_of_two_braces() {
        let pieces = built(&MAKER, &[]).unwrap();
        assert_eq!(named(&pieces, "Side").count(), 2);
        assert_eq!(named(&pieces, "Side").cuts().len(), 2);
        assert_eq!(named(&pieces, "Brace").count(), 2);
    }

    #[test]
    fn a_brace_is_as_long_as_the_stand_is_wide() {
        let pieces = built(&MAKER, &[("width", 340.0)]).unwrap();
        assert_eq!(size_of(named(&pieces, "Brace").outline())[0], 340.0);
    }

    #[test]
    fn a_brace_has_a_tab_at_each_end_and_a_shoulder_that_stops_it_against_the_sides() {
        let pieces = built(&MAKER, &[("width", 300.0)]).unwrap();
        let brace = named(&pieces, "Brace").outline();
        let tall = size_of(brace)[1];
        let tab = tall - SHOULDER;
        // At each end, over the thickness of a board, the brace is only as tall as its tab.
        let height_at = |x: f64| brace.iter().filter(|p| (p[0] - x).abs() < 1e-9).map(|p| p[1]).fold(f64::MIN, f64::max);
        assert!((height_at(0.0) - tab).abs() < 1e-9 && (height_at(300.0) - tab).abs() < 1e-9);
        // Between the sides, it is the full height, and the shoulder faces are a board in from each end.
        assert!((height_at(18.0) - tall).abs() < 1e-9 && (height_at(282.0) - tall).abs() < 1e-9);
        // The slot a side has for it is as tall as the tab, not the body: the body cannot go through.
        let slot_tall = size_of(&named(&pieces, "Side").cuts()[0])[1];
        assert!(slot_tall < tall && slot_tall >= tab, "{slot_tall} {tab} {tall}");
    }

    #[test]
    fn the_slope_rises_by_the_tilt_over_the_depth_of_the_laptop() {
        let pieces = built(&MAKER, &[("depth", 300.0), ("tilt", 20.0), ("front", 20.0), ("laptop", 10.0)]).unwrap();
        let [wide, tall] = size_of(named(&pieces, "Side").outline());
        let tilt = 20f64.to_radians();
        assert!((wide - (12.0 + 300.0 * tilt.cos())).abs() < 1e-6, "{wide}");
        assert!((tall - (20.0 + 300.0 * tilt.sin())).abs() < 1e-6, "{tall}");
    }

    #[test]
    fn the_lip_is_a_laptop_thickness_above_the_slope_at_the_front() {
        let pieces = built(&MAKER, &[("laptop", 14.0), ("front", 20.0)]).unwrap();
        let outline = named(&pieces, "Side").outline();
        let highest_at_the_front = outline.iter().filter(|p| p[0] < 1e-9).map(|p| p[1]).fold(f64::MIN, f64::max);
        assert!((highest_at_the_front - 34.0).abs() < 1e-6, "{highest_at_the_front}");
    }

    #[test]
    fn sides_too_low_for_the_braces_are_refused() {
        let board = Common::new(30.0, 6.0, 0.2);
        let mut values = Values::starting(SETTINGS);
        values.set(&SETTINGS[0], 150.0);
        values.set(&SETTINGS[2], 10.0);
        values.set(&SETTINGS[3], 10.0);
        assert!(matches!(MAKER.pieces(&values, &board), Err(MakerProblem::NoRoom { .. })));
    }
}
