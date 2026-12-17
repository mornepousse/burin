//! A frame for a photograph, in layers glued together: the front with its window, a mat with a smaller one
//! if asked, a spacer whose opening holds the photograph, and the back. The mat is a layer as big as the front,
//! in front of the spacer, so the whole depth of the spacer's opening is left to the photograph. A stand, a triangle with a tab through
//! a slot in the back, props the frame leaning back.

use super::plates::{rectangle, with_window};
use super::prop::Prop;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// How much room the opening of the spacer leaves round the photograph, in mm.
const PHOTO_ROOM: f64 = 1.0;
/// The place of the choice "With a mat".
const WITH_MAT: usize = 1;
/// How much of the frame's height the stand's slope takes.
const STAND_SHARE: f64 = 0.6;

/// The frame's settings; lengths in mm. The overlap is how far the front covers the edge of the photograph,
/// the mat's width how far the mat does.
const SETTINGS: &[Setting] = &[
    Setting::length("width", "Photograph width", 100.0, 40.0, 400.0),
    Setting::length("height", "Photograph height", 150.0, 40.0, 400.0),
    Setting::length("frame", "Width of the frame", 25.0, 12.0, 80.0),
    Setting::length("overlap", "Edge of the photograph the front covers", 6.0, 2.0, 20.0),
    Setting::choice("mat", "Mat", &["No mat", "With a mat"], 1),
    Setting::length("mat_width", "Width of the mat", 15.0, 8.0, 60.0).only_when("mat", WITH_MAT),
    Setting::angle("lean", "Angle from the table", 75.0, 45.0, 80.0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "photo_frame",
    family: Family::Home,
    name: "Photo Frame",
    about: "A frame in layers for a photograph, with a mat if you like and a stand at the back that leans it.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The layers and the stand.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let (width, height) = (values.get("width"), values.get("height"));
    let (frame, overlap) = (values.get("frame"), values.get("overlap"));
    let outer = [width + 2.0 * frame, height + 2.0 * frame];
    let middle = [outer[0] / 2.0, outer[1] / 2.0];
    let layer =
        |name: &'static str, opening: [f64; 2]| with_window(Piece::new(name, rectangle(outer[0], outer[1])), middle, opening, common);
    let mut pieces = vec![layer("Front", [width - 2.0 * overlap, height - 2.0 * overlap])];
    if values.count("mat") == WITH_MAT {
        let narrow = [width - 2.0 * values.get("mat_width"), height - 2.0 * values.get("mat_width")];
        if narrow[0] < common.cutter() || narrow[1] < common.cutter() || values.get("mat_width") <= overlap {
            return Err(MakerProblem::NoRoom { what: "The mat is too wide, or not wider than the front's edge" });
        }
        pieces.push(layer("Mat", narrow));
    }
    pieces.push(layer("Spacer", [width + PHOTO_ROOM, height + PHOTO_ROOM]));
    let stand = Prop::new(outer[1] * STAND_SHARE, values.get("lean"));
    let back = Piece::new("Back", rectangle(outer[0], outer[1])).with_cut(stand.slot_in_board(outer[0] / 2.0, common));
    pieces.push(back);
    pieces.push(stand.piece("Stand", common)?);
    Ok(pieces)
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, named, size_of};
    use super::*;

    #[test]
    fn it_makes_the_layers_and_a_stand() {
        let pieces = built(&MAKER, &[]).unwrap();
        let names: Vec<_> = pieces.iter().map(Piece::name).collect();
        assert_eq!(names, ["Front", "Mat", "Spacer", "Back", "Stand"]);
    }

    #[test]
    fn without_a_mat_there_is_no_mat_layer() {
        let pieces = built(&MAKER, &[("mat", 0.0)]).unwrap();
        assert!(pieces.iter().all(|p| p.name() != "Mat"));
    }

    #[test]
    fn the_layers_are_as_big_as_the_photograph_and_the_frame_round_it() {
        let pieces = built(&MAKER, &[("width", 100.0), ("height", 130.0), ("frame", 20.0)]).unwrap();
        for name in ["Front", "Spacer", "Back"] {
            assert_eq!(size_of(named(&pieces, name).outline()), [140.0, 170.0], "{name}");
        }
    }

    #[test]
    fn the_front_covers_the_edge_of_the_photograph_and_the_mat_more() {
        let pieces = built(&MAKER, &[("width", 100.0), ("height", 130.0), ("overlap", 5.0), ("mat_width", 12.0)]).unwrap();
        let front = size_of(&named(&pieces, "Front").cuts()[0]);
        let mat = size_of(&named(&pieces, "Mat").cuts()[0]);
        // The reliefs at the corners reach a little past each opening.
        assert!((front[0] - 90.0).abs() < 3.0 && (front[1] - 120.0).abs() < 3.0, "{front:?}");
        assert!((mat[0] - 76.0).abs() < 3.0 && (mat[1] - 106.0).abs() < 3.0, "{mat:?}");
    }

    #[test]
    fn the_mat_is_a_layer_in_front_of_the_spacer_so_the_photograph_has_the_depth_of_the_opening() {
        let pieces = built(&MAKER, &[("width", 100.0), ("height", 130.0), ("frame", 20.0)]).unwrap();
        let names: Vec<_> = pieces.iter().map(Piece::name).collect();
        assert_eq!(names, ["Front", "Mat", "Spacer", "Back", "Stand"]);
        let mat = named(&pieces, "Mat");
        let opening = size_of(&named(&pieces, "Spacer").cuts()[0]);
        // The mat is as big as the other layers: it cannot sit inside the spacer's opening.
        assert_eq!(size_of(mat.outline()), [140.0, 170.0]);
        assert!(size_of(mat.outline())[0] > opening[0] && size_of(mat.outline())[1] > opening[1]);
        // The mat's window is smaller than the photograph, so the mat hides its edge from the front.
        let window = size_of(&mat.cuts()[0]);
        assert!(window[0] < 100.0 && window[1] < 130.0, "{window:?}");
    }

    #[test]
    fn the_spacer_opening_holds_the_photograph() {
        let pieces = built(&MAKER, &[("width", 100.0), ("height", 130.0)]).unwrap();
        let opening = size_of(&named(&pieces, "Spacer").cuts()[0]);
        assert!(opening[0] >= 101.0 - 1e-9 && opening[1] >= 131.0 - 1e-9, "{opening:?}");
    }

    #[test]
    fn a_mat_not_wider_than_the_front_covers_is_refused() {
        let refused = built(&MAKER, &[("overlap", 20.0), ("mat_width", 10.0)]);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }
}
