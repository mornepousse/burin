//! A sign for a desk: a plate that leans back on two stands. Each stand is a triangle with a tab on its
//! slanting side that goes through a slot in the plate, square to it. A border can be engraved round the
//! plate.

use super::plates::rectangle;
use super::prop::Prop;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// How far the slot of a stand is from the side of the plate, in mm.
const SIDE_MARGIN: f64 = 15.0;
/// How far the engraved border is from the edge of the plate, in mm.
const BORDER_MARGIN: f64 = 5.0;

/// The sign's settings; lengths in mm. The height is the plate's, up its slope.
const SETTINGS: &[Setting] = &[
    Setting::length("width", "Width", 150.0, 80.0, 500.0),
    Setting::length("height", "Height", 80.0, 50.0, 300.0),
    Setting::angle("angle", "Angle from the desk", 60.0, 30.0, 80.0),
    Setting::check("border", "Engrave a border", true),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "desk_sign",
    family: Family::Home,
    name: "Desk Sign",
    about: "A plate for a name or a message that leans back on two stands, each held by a tab through a slot in the plate.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The plate with its slots and its border, and the stand, twice.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let t = common.thickness();
    let (width, height) = (values.get("width"), values.get("height"));
    let stand = Prop::new(height, values.get("angle"));
    let apart = width - 2.0 * (SIDE_MARGIN + t);
    if apart < common.cutter() {
        return Err(MakerProblem::NoRoom { what: "The plate is too narrow for two stands" });
    }
    let mut plate = Piece::new("Plate", rectangle(width, height));
    for across in [SIDE_MARGIN + t / 2.0, width - SIDE_MARGIN - t / 2.0] {
        plate = plate.with_cut(stand.slot_in_board(across, common));
    }
    if values.on("border") {
        plate = plate.with_engraving(border(width, height));
    }
    Ok(vec![plate, stand.piece("Stand", common)?.copies(2)])
}

/// The line engraved round the plate, closed.
fn border(width: f64, height: f64) -> Vec<[f64; 2]> {
    let (low, right, top) = (BORDER_MARGIN, width - BORDER_MARGIN, height - BORDER_MARGIN);
    vec![[low, low], [right, low], [right, top], [low, top], [low, low]]
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, named, size_of};
    use super::*;

    #[test]
    fn it_makes_a_plate_with_a_slot_for_each_of_two_stands() {
        let pieces = built(&MAKER, &[]).unwrap();
        assert_eq!(named(&pieces, "Plate").cuts().len(), 2);
        assert_eq!(named(&pieces, "Stand").count(), 2);
    }

    #[test]
    fn a_stand_is_as_long_as_the_plate_leans_and_as_tall() {
        let pieces = built(&MAKER, &[("height", 100.0), ("angle", 60.0)]).unwrap();
        let [along, up] = size_of(named(&pieces, "Stand").outline());
        // The tab stands out of the slope: it adds to the box round the triangle.
        assert!(along >= 100.0 * 60f64.to_radians().cos() - 1e-6, "{along}");
        assert!(up >= 100.0 * 60f64.to_radians().sin() - 1e-6, "{up}");
        assert!(up < 100.0 * 60f64.to_radians().sin() + 18.0 + 1e-6, "{up}");
    }

    #[test]
    fn the_slots_are_a_board_wide_and_a_third_of_the_plate_tall() {
        let pieces = built(&MAKER, &[("height", 90.0)]).unwrap();
        let [wide, tall] = size_of(&named(&pieces, "Plate").cuts()[0]);
        // The reliefs at the corners reach a little past the slot itself.
        assert!((wide - 18.2).abs() < 2.0, "{wide}");
        assert!((tall - 30.2).abs() < 2.0, "{tall}");
    }

    #[test]
    fn the_border_is_engraved_only_when_asked() {
        assert_eq!(named(&built(&MAKER, &[]).unwrap(), "Plate").engraved().len(), 1);
        assert!(named(&built(&MAKER, &[("border", 0.0)]).unwrap(), "Plate").engraved().is_empty());
    }

    #[test]
    fn a_plate_too_narrow_for_two_stands_is_refused() {
        let board = Common::new(30.0, 6.0, 0.2);
        let mut values = Values::starting(SETTINGS);
        values.set(&SETTINGS[0], 80.0);
        assert!(matches!(MAKER.pieces(&values, &board), Err(MakerProblem::NoRoom { .. })));
    }
}
