//! A shelf on the wall with slanted rectangular holes, a little wider one after the other, for
//! flat wrenches to stand in side by side like a fan. The shelf is held by a tab through a slot in the back.

use super::back::{level, Back};
use super::hanging::{Hanging, HANG_HOLE, HANG_SINK};
use super::room::hole_for_tool;
use super::shelf::{blank, slots};
use crate::boxes::outline::finished;
use crate::geom::P;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// The relief at the corners of a hole: none, the hole is made bigger so that the cutter's round corners leave room.
const NO_RELIEF: f64 = 0.0;
/// The board left between holes, and at each end of the shelf, in mm.
const BETWEEN: f64 = 10.0;
/// The board left between the holes and the front or the back of the shelf, in mm.
const EDGE: f64 = 10.0;

/// The holder's settings; lengths in mm. The first hole is for the narrowest wrench, each next one is a step wider.
const SETTINGS: &[Setting] = &[
    Setting::count("wrenches", "Wrenches", 5, 3, 12),
    Setting::length("smallest", "Width of the narrowest wrench", 8.0, 4.25, 40.0),
    Setting::length("step", "How much wider each next wrench is", 2.0, 0.0, 10.0),
    Setting::length("thickness", "Thickness of a wrench", 6.0, 4.25, 20.0),
    Setting::angle("slant", "Slant of the holes", 15.0, 0.0, 60.0),
    Setting::length("depth", "Depth of the shelf", 60.0, 32.25, 200.0),
    HANG_HOLE,
    HANG_SINK,
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "wrench_holder",
    family: Family::Wall,
    name: "Wrench Holder",
    about: "A shelf for the wall with slanted holes, each a little wider than the last, for flat wrenches to stand in.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// A hole of this width and thickness turned by `angle` radians about its centre, as a clockwise outline with square corners.
fn slanted_hole(centre: P, size: [f64; 2], angle: f64) -> Vec<P> {
    let (hw, hh) = (size[0] / 2.0, size[1] / 2.0);
    let corners = [[-hw, -hh], [-hw, hh], [hw, hh], [hw, -hh]];
    let (cos, sin) = (angle.cos(), angle.sin());
    let turned: Vec<P> = corners.iter().map(|c| [centre[0] + c[0] * cos - c[1] * sin, centre[1] + c[0] * sin + c[1] * cos]).collect();
    finished(&turned, NO_RELIEF)
}

/// How wide and how tall a hole of that size is once turned by `angle` radians.
fn turned_extent(size: [f64; 2], angle: f64) -> [f64; 2] {
    let (cos, sin) = (angle.cos().abs(), angle.sin().abs());
    [size[0] * cos + size[1] * sin, size[0] * sin + size[1] * cos]
}

/// The back and the shelf with its holes.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let (smallest, step, thickness) = (values.get("smallest"), values.get("step"), values.get("thickness"));
    let (angle, depth) = (values.get("slant").to_radians(), values.get("depth"));
    let count = values.count("wrenches");
    let sizes: Vec<[f64; 2]> = (0..count).map(|k| hole_for_tool([smallest + k as f64 * step, thickness], common)).collect();
    let mut cursor = BETWEEN;
    let mut centres = Vec::new();
    for size in &sizes {
        let extent = turned_extent(*size, angle);
        if extent[1] > depth - 2.0 * EDGE {
            return Err(MakerProblem::NoRoom { what: "The shelf is too shallow for the slanted holes" });
        }
        centres.push([cursor + extent[0] / 2.0, depth / 2.0]);
        cursor += extent[0] + BETWEEN;
    }
    let width = cursor;
    let mut shelf = Piece::new("Shelf", blank(width, depth, common).outline(common.relief()));
    for (centre, size) in centres.iter().zip(&sizes) {
        shelf = shelf.with_cut(slanted_hole(*centre, *size, angle));
    }
    let back = Back::new(width, common.thickness()).with_cuts(slots(width, &[level(0.0)], common)).piece(&Hanging::of(values), common)?;
    Ok(vec![back, shelf])
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, built_with_cutter, named, size_of, tool_seats};
    use super::*;

    #[test]
    fn the_shelf_has_a_hole_for_each_wrench() {
        let pieces = built(&MAKER, &[("wrenches", 6.0)]).unwrap();
        assert_eq!(named(&pieces, "Shelf").cuts().len(), 6);
    }

    #[test]
    fn each_hole_is_wider_than_the_one_before_by_the_step() {
        let pieces = built(&MAKER, &[("slant", 0.0), ("step", 3.0), ("smallest", 10.0)]).unwrap();
        let widths: Vec<f64> = named(&pieces, "Shelf")
            .cuts()
            .iter()
            .map(|c| c.iter().map(|p| p[0]).fold(f64::MIN, f64::max) - c.iter().map(|p| p[0]).fold(f64::MAX, f64::min))
            .collect();
        // The reliefs at the corners reach a little past the hole itself, the same each time.
        for pair in widths.windows(2) {
            assert!((pair[1] - pair[0] - 3.0).abs() < 1e-6, "{widths:?}");
        }
    }

    #[test]
    fn slanting_the_holes_makes_the_shelf_wider() {
        let upright = built(&MAKER, &[("slant", 0.0)]).unwrap();
        let slanted = built(&MAKER, &[("slant", 30.0)]).unwrap();
        assert!(named(&slanted, "Shelf").size()[0] > named(&upright, "Shelf").size()[0]);
    }

    #[test]
    fn holes_that_do_not_fit_the_depth_when_slanted_are_refused() {
        let refused = built(&MAKER, &[("depth", 30.0), ("slant", 60.0), ("smallest", 40.0)]);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }

    #[test]
    fn a_square_wrench_of_the_size_asked_seats_in_its_hole_with_a_small_and_a_big_cutter() {
        for cutter in [6.0, 12.0] {
            let changes = [("smallest", 20.0), ("thickness", 20.0), ("slant", 0.0), ("wrenches", 2.0), ("depth", 70.0)];
            let pieces = built_with_cutter(&MAKER, &changes, cutter).unwrap();
            let hole = size_of(&named(&pieces, "Shelf").cuts()[0]);
            assert!(tool_seats(hole, [20.0, 20.0], cutter / 2.0), "cutter {cutter}: hole {hole:?}");
        }
    }
}
