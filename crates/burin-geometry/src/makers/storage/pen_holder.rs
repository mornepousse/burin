//! An open box for pens, with two plates with a grid of holes at two heights: the pens go through both
//! and stand upright. Each plate is held by a tab through a slot in every wall.

use super::frame::Frame;
use super::holes::with_hole;
use super::shelves::Shelves;
use super::walls::Walls;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// How much wider than a pen its hole is, in mm.
const PEN_ROOM: f64 = 1.0;

/// The box's settings; lengths in mm. The top plate's drop is from the rim to its top face.
const SETTINGS: &[Setting] = &[
    Setting::length("width", "Width", 120.0, 100.0, 600.0),
    Setting::length("depth", "Depth", 120.0, 100.0, 600.0),
    Setting::length("height", "Height", 150.0, 135.0, 600.0),
    Setting::length("drop", "Top plate below the rim", 10.0, 7.0, 200.0),
    Setting::length("gap", "Space between the plates", 80.0, 25.0, 400.0),
    Setting::count("columns", "Pens across", 4, 1, 20),
    Setting::count("rows", "Pens from front to back", 4, 1, 20),
    Setting::length("pen", "Pen diameter", 12.0, 3.0, 60.0),
    Setting::length("cap", "Cap diameter", 16.0, 3.0, 80.0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "pen_holder",
    family: Family::Storage,
    name: "Pen Holder",
    about: "An open box for pens, with two plates of round holes at two heights to hold them upright.",
    settings: SETTINGS,
    joints: Joints::Fingers,
    stackable: true,
    assembly: Assembly::glued(),
    build,
};

/// The floor and walls, and the two plates.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let (w, d, h) = (values.get("width"), values.get("depth"), values.get("height"));
    let t = common.thickness();
    let top = h - values.get("drop") - t;
    let levels = [top, top - values.get("gap")];
    let rack = Shelves::new(w, d, true);
    rack.fit(&levels, h, common)?;
    let (columns, rows) = (values.count("columns"), values.count("rows"));
    let cells = [(w - 2.0 * t) / columns as f64, (d - 2.0 * t) / rows as f64];
    if cells[0].min(cells[1]) < values.get("cap").max(values.get("pen") + PEN_ROOM) {
        return Err(MakerProblem::NoRoom { what: "The caps don't fit side by side" });
    }
    let walls = rack.slots(Walls::new(&Frame::flat([w, d, h]), common)?, &levels, common);
    let hole = values.get("pen") + PEN_ROOM;
    let plate = (0..columns).flat_map(|i| (0..rows).map(move |j| (i, j))).fold(rack.plate("Plate", common), |plate, (i, j)| {
        with_hole(plate, [t + (i as f64 + 0.5) * cells[0], t + (j as f64 + 0.5) * cells[1]], hole, common)
    });
    let mut pieces = walls.into_pieces()?;
    pieces.push(plate.copies(2));
    Ok(pieces)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn common() -> Common {
        Common::new(18.0, 6.0, 0.2)
    }

    /// The pieces for these values at their start but for `changes`.
    fn made(changes: &[(&str, f64)]) -> Result<Vec<Piece>, MakerProblem> {
        let mut values = Values::starting(SETTINGS);
        for (key, v) in changes {
            values.set(SETTINGS.iter().find(|s| s.key() == *key).unwrap(), *v);
        }
        MAKER.pieces(&values, &common())
    }

    fn named<'a>(pieces: &'a [Piece], name: &str) -> &'a Piece {
        pieces.iter().find(|p| p.name() == name).unwrap()
    }

    #[test]
    fn two_plates_each_with_a_hole_for_every_pen() {
        let pieces = made(&[("columns", 3.0), ("rows", 2.0)]).unwrap();
        let plate = named(&pieces, "Plate");
        assert_eq!(plate.count(), 2);
        assert_eq!(plate.cuts().len(), 6);
    }

    #[test]
    fn the_plates_are_a_gap_apart_in_the_walls() {
        let pieces = made(&[("gap", 70.0)]).unwrap();
        let centres: Vec<f64> =
            named(&pieces, "Back").cuts().iter().map(|c| c.iter().map(|p| p[1]).sum::<f64>() / c.len() as f64).collect();
        assert_eq!(centres.len(), 2);
        assert!((centres[0] - centres[1]).abs() - 70.0 < 1.0 && (centres[0] - centres[1]).abs() > 69.0, "{centres:?}");
    }

    #[test]
    fn a_hole_is_a_pen_wide_and_a_millimetre_more() {
        let pieces = made(&[("pen", 10.0)]).unwrap();
        let hole = &named(&pieces, "Plate").cuts()[0];
        let (lo, hi) = hole.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p[0]), hi.max(p[0])));
        assert!((hi - lo - 11.0).abs() < 0.01, "{}", hi - lo);
    }

    #[test]
    fn caps_that_do_not_fit_side_by_side_are_refused() {
        let refused = made(&[("columns", 8.0), ("cap", 20.0)]);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }

    #[test]
    fn plates_too_near_each_other_are_refused() {
        // The smallest gap leaves room between two plates of 18 mm, not of 24.
        assert!(made(&[("gap", 25.0)]).is_ok());
        let mut values = Values::starting(SETTINGS);
        values.set(SETTINGS.iter().find(|s| s.key() == "gap").unwrap(), 25.0);
        let refused = MAKER.pieces(&values, &Common::new(24.0, 6.0, 0.2));
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }
}
