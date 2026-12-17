//! A stand for an open book, a ring file or a stack of leaflets: a rest the book leans on, tilted back, and a
//! shelf its bottom edge stands on, at a right angle to the rest. Two sides, each one flat profile, carry both:
//! a tab on each of its two upper edges goes through a slot, square to the board lying on that edge.

use super::plates::rectangle;
use super::tabbed_edge::with_tab;
use crate::geom::P;
use crate::makers::storage::slot::slot;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// How far from the end of the rest or the shelf the side's tab is, in mm.
const SIDE_MARGIN: f64 = 12.0;
/// Where the tab starts and ends along a board's edge, as shares of its length.
const TAB_FROM: f64 = 1.0 / 3.0;
const TAB_TO: f64 = 2.0 / 3.0;

/// The stand's settings; lengths in mm. The rest's length is up its slope, the depth is the book's.
const SETTINGS: &[Setting] = &[
    Setting::length("width", "Width", 297.0, 120.0, 600.0),
    Setting::length("length", "Length of the rest", 210.0, 80.0, 400.0),
    Setting::length("depth", "Depth of the shelf", 40.0, 10.0, 120.0),
    Setting::angle("lean", "Angle from the table", 75.0, 50.0, 85.0),
    Setting::length("under", "Height under the shelf", 25.0, 10.0, 100.0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "book_stand",
    family: Family::Home,
    name: "Book Stand",
    about: "A stand for a book or a file: a tilted rest and a shelf at a right angle to it, held by two sides.",
    settings: SETTINGS,
    joints: Joints::None,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The rest, the shelf and the two sides.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let t = common.thickness();
    let (width, length, depth) = (values.get("width"), values.get("length"), values.get("depth"));
    let shelf = depth + t;
    let across = [SIDE_MARGIN + t / 2.0, width - SIDE_MARGIN - t / 2.0];
    let tab_slot = |long: f64| [t + common.play(), long * (TAB_TO - TAB_FROM) + common.play()];
    let rest = Piece::new("Rest", rectangle(width, length));
    let rest = across.iter().fold(rest, |piece, x| piece.with_cut(slot([*x, length / 2.0], tab_slot(length), common.relief())));
    let ledge = Piece::new("Shelf", rectangle(width, shelf));
    let ledge = across.iter().fold(ledge, |piece, x| piece.with_cut(slot([*x, shelf / 2.0], tab_slot(shelf), common.relief())));
    let side = Piece::new("Side", side_outline(values, t, common.relief())?).copies(2);
    Ok(vec![rest, ledge, side])
}

/// The profile of a side: the floor, the back, the slope the rest lies on and the edge the shelf lies on,
/// which meet at a right angle at the corner of the rest and the shelf.
fn side_outline(values: &Values, t: f64, relief: f64) -> Result<Vec<P>, MakerProblem> {
    let (length, depth, under) = (values.get("length"), values.get("depth"), values.get("under"));
    let lean = values.get("lean").to_radians();
    let shelf = depth + t;
    // The corner where the rest meets the shelf; the shelf edge goes from it towards the front, up a little.
    let corner: P = [shelf * lean.sin(), under];
    let up = [lean.cos(), lean.sin()];
    let top: P = [corner[0] + (t + length) * up[0], corner[1] + (t + length) * up[1]];
    let front: P = [0.0, under + shelf * lean.cos()];
    let tab = [length * TAB_FROM, length * TAB_TO];
    let mut outline: Vec<P> = vec![[0.0, 0.0], [top[0], 0.0]];
    outline.extend(with_tab(top, corner, tab, t));
    outline.extend(with_tab(corner, front, [shelf * TAB_FROM, shelf * TAB_TO], t));
    // with_tab leaves its end out: the front corner is added, so the side runs under the whole shelf.
    outline.push(front);
    Ok(crate::boxes::outline::finished(&outline, relief))
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, named, size_of};
    use super::*;

    #[test]
    fn it_makes_a_rest_a_shelf_and_two_sides() {
        let pieces = built(&MAKER, &[]).unwrap();
        let names: Vec<_> = pieces.iter().map(Piece::name).collect();
        assert_eq!(names, ["Rest", "Shelf", "Side"]);
        assert_eq!(named(&pieces, "Side").count(), 2);
    }

    #[test]
    fn the_rest_and_the_shelf_each_have_a_slot_for_each_side() {
        let pieces = built(&MAKER, &[]).unwrap();
        assert_eq!(named(&pieces, "Rest").cuts().len(), 2);
        assert_eq!(named(&pieces, "Shelf").cuts().len(), 2);
    }

    #[test]
    fn the_shelf_is_the_depth_asked_and_a_board_more() {
        let pieces = built(&MAKER, &[("depth", 50.0), ("width", 200.0)]).unwrap();
        assert_eq!(size_of(named(&pieces, "Shelf").outline()), [200.0, 68.0]);
        assert_eq!(size_of(named(&pieces, "Rest").outline()), [200.0, 210.0]);
    }

    #[test]
    fn the_side_is_as_wide_and_as_tall_as_the_slope_and_the_shelf_make_it() {
        let pieces = built(&MAKER, &[("lean", 60.0), ("length", 200.0), ("depth", 40.0), ("under", 20.0)]).unwrap();
        let [wide, tall] = size_of(named(&pieces, "Side").outline());
        let lean = 60f64.to_radians();
        assert!((wide - (58.0 * lean.sin() + 218.0 * lean.cos())).abs() < 1e-6, "{wide}");
        assert!((tall - (20.0 + 218.0 * lean.sin())).abs() < 1e-6, "{tall}");
    }

    #[test]
    fn the_side_runs_under_the_whole_depth_of_the_shelf_to_its_front_corner() {
        let pieces = built(&MAKER, &[("lean", 60.0), ("depth", 40.0), ("under", 20.0)]).unwrap();
        let outline = named(&pieces, "Side").outline();
        let lean = 60f64.to_radians();
        let front_height = 20.0 + 58.0 * lean.cos();
        let has_front = outline.iter().any(|p| p[0].abs() < 1e-6 && (p[1] - front_height).abs() < 1e-6);
        assert!(has_front, "the front corner [0, {front_height}] is a vertex of {outline:?}");
        // The front edge is straight up from the floor, not a slant cutting the shelf's outer third.
        let on_front: Vec<&[f64; 2]> = outline.iter().filter(|p| p[0].abs() < 1e-6).collect();
        assert!(on_front.iter().any(|p| p[1].abs() < 1e-6), "the bottom front corner is at the origin");
    }
}
