//! A stand for a phone: a plate the phone leans on, two supports under it that its bottom edge rests on
//! with a gap between them for a cable, and two triangular stands behind. The supports and the stands are
//! held by tabs through slots in the plate.

use super::plates::rectangle;
use super::prop::Prop;
use crate::makers::wall::rib::Rib;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// How far the slot of a triangular stand is from the side of the plate, in mm.
const SIDE_MARGIN: f64 = 6.0;
/// How much room is left between a stand's slot and the phone, in mm.
const PHONE_ROOM: f64 = 4.0;
/// How tall a support is under the phone's edge, in mm.
const SUPPORT_HEIGHT: f64 = 14.0;
/// How far the lip of a support rises above its top, and how wide it is, in mm.
const LIP_UP: f64 = 10.0;
const LIP_WIDTH: f64 = 8.0;

/// The stand's settings; lengths in mm. The lean is counted from upright.
const SETTINGS: &[Setting] = &[
    Setting::length("width", "Width of the phone", 75.0, 50.0, 120.0),
    Setting::length("height", "Height of the phone", 145.0, 80.0, 250.0),
    Setting::length("depth", "Thickness of the phone", 12.0, 6.0, 30.0),
    Setting::angle("lean", "Lean from upright", 25.0, 10.0, 50.0),
    Setting::length("margin", "Plate under the phone", 30.0, 20.0, 80.0),
    Setting::length("gap", "Gap between the supports", 20.0, 10.0, 60.0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "phone_stand",
    family: Family::Home,
    name: "Phone Stand",
    about: "A plate that holds a phone leaning back, on two supports with a gap for the charging cable.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The plate with its slots, the two supports and the stand twice.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let t = common.thickness();
    let (width, height, depth) = (values.get("width"), values.get("height"), values.get("depth"));
    let (margin, gap) = (values.get("margin"), values.get("gap"));
    let plate_width = width + 2.0 * (SIDE_MARGIN + t + PHONE_ROOM);
    let plate_height = margin + height;
    let prop = Prop::new(plate_height, 90.0 - values.get("lean"));
    let reach = depth + LIP_WIDTH;
    let body = vec![
        [0.0, 0.0],
        [reach, 0.0],
        [reach, SUPPORT_HEIGHT + LIP_UP],
        [depth, SUPPORT_HEIGHT + LIP_UP],
        [depth, SUPPORT_HEIGHT],
        [0.0, SUPPORT_HEIGHT],
    ];
    let support = Rib::new("Support", body);
    let base = margin - SUPPORT_HEIGHT;
    let spots = [plate_width / 2.0 - gap / 2.0 - t / 2.0, plate_width / 2.0 + gap / 2.0 + t / 2.0];
    let mut plate = Piece::new("Plate", rectangle(plate_width, plate_height));
    for across in [SIDE_MARGIN + t / 2.0, plate_width - SIDE_MARGIN - t / 2.0] {
        plate = plate.with_cut(prop.slot_in_board(across, common));
    }
    for at in spots {
        plate = plate.with_cut(support.slot_in_back(at, base, common));
    }
    Ok(vec![plate, support.piece(common).copies(2), prop.piece("Stand", common)?.copies(2)])
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, named, size_of};
    use super::*;

    #[test]
    fn it_makes_a_plate_two_supports_and_two_stands() {
        let pieces = built(&MAKER, &[]).unwrap();
        let names: Vec<_> = pieces.iter().map(Piece::name).collect();
        assert_eq!(names, ["Plate", "Support", "Stand"]);
        assert_eq!(named(&pieces, "Plate").cuts().len(), 4);
        assert_eq!(named(&pieces, "Support").count(), 2);
    }

    #[test]
    fn the_plate_is_wider_than_the_phone_by_a_stand_each_side() {
        let pieces = built(&MAKER, &[("width", 80.0), ("height", 150.0), ("margin", 30.0)]).unwrap();
        let [wide, tall] = size_of(named(&pieces, "Plate").outline());
        assert!((wide - (80.0 + 2.0 * (6.0 + 18.0 + 4.0))).abs() < 1e-9, "{wide}");
        assert_eq!(tall, 180.0);
    }

    #[test]
    fn the_two_supports_are_the_gap_apart() {
        let pieces = built(&MAKER, &[("gap", 24.0)]).unwrap();
        let cuts = named(&pieces, "Plate").cuts();
        let middles: Vec<f64> = cuts[2..].iter().map(|cut| size_of(cut)[0]).collect();
        assert_eq!(middles.len(), 2);
        let low = |cut: &Vec<[f64; 2]>| cut.iter().map(|p| p[0]).fold(f64::MAX, f64::min);
        let high = |cut: &Vec<[f64; 2]>| cut.iter().map(|p| p[0]).fold(f64::MIN, f64::max);
        let between = low(&cuts[3]) - high(&cuts[2]);
        // Each slot has a board and the play across; the cables go through what is between them.
        assert!((between - (24.0 - 0.2)).abs() < 3.0, "{between}");
    }

    #[test]
    fn a_stand_leans_the_plate_the_angle_asked_from_upright() {
        let pieces = built(&MAKER, &[("lean", 30.0), ("height", 150.0), ("margin", 30.0)]).unwrap();
        let [base, rise] = size_of(named(&pieces, "Stand").outline());
        assert!(rise >= 180.0 * 60f64.to_radians().sin() - 1e-6 && base >= 180.0 * 60f64.to_radians().cos() - 1e-6, "{base} {rise}");
    }
}
