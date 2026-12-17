//! A bird house: a floor and four walls jointed with fingers, the front and the back topped with a gable.
//! The roof is two boards that lie on the gables' slopes. Each gable has a tab standing out of each slope,
//! square to it, that goes through a slot in the roof board, so nothing is cut at an angle.

use super::carcass::Carcass;
use super::plates::rectangle;
use super::tabbed_edge::with_tab;
use crate::geom::P;
use crate::makers::joints::{jointed, jointed_trimmed};
use crate::makers::storage::holes::with_hole;
use crate::makers::storage::slot::slot;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};
use std::cell::Cell;
use std::f64::consts::SQRT_2;

/// How much board is left round the entrance hole, between it and an edge or the floor, in mm.
const HOLE_MARGIN: f64 = 8.0;
/// Where the tab of a gable starts and ends along its slope, as shares of the slope.
const TAB_FROM: f64 = 1.0 / 3.0;
const TAB_TO: f64 = 2.0 / 3.0;

/// The house's settings; lengths in mm, the outside of the walls. The height is of the walls, without the gable.
const SETTINGS: &[Setting] = &[
    Setting::length("width", "Width", 140.0, 100.0, 400.0),
    Setting::length("depth", "Depth", 140.0, 100.0, 400.0),
    Setting::length("height", "Height of the walls", 180.0, 150.0, 500.0),
    Setting::length("hole", "Entrance hole diameter", 32.0, 20.0, 60.0),
    Setting::length("hole_height", "Height of the hole above the floor", 80.0, 30.0, 300.0),
    Setting::length("overhang", "Roof overhang", 30.0, 0.0, 120.0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "bird_house",
    family: Family::Home,
    name: "Bird House",
    about: "A box with a round entrance and a roof of two boards on the gables, each held by tabs through slots.",
    settings: SETTINGS,
    joints: Joints::Fingers,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The floor, the front with its entrance, the back, the two sides and the two roof boards.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let t = common.thickness();
    let (w, d, h) = (values.get("width"), values.get("depth"), values.get("height"));
    let carcass = Carcass::new([w, d, h], true, common)?;
    let (hole, hole_at) = (values.get("hole"), t + values.get("hole_height"));
    if hole / 2.0 > w / 2.0 - t - HOLE_MARGIN || hole_at - hole / 2.0 < t + HOLE_MARGIN || hole_at + hole / 2.0 > h - HOLE_MARGIN {
        return Err(MakerProblem::NoRoom { what: "The entrance hole doesn't fit in the front" });
    }
    let gable = |name: &'static str| -> Result<Piece, MakerProblem> {
        // La découpe reçoit un contour et rend un contour : le refus est gardé ici, puis rendu.
        let refusal: Cell<Option<MakerProblem>> = Cell::new(None);
        let wall = jointed_trimmed(name, &carcass.wall(), common, |outline| match gabled(outline, w, t) {
            Ok(with_gable) => with_gable,
            Err(problem) => {
                refusal.set(Some(problem));
                outline.to_vec()
            }
        });
        match refusal.take() {
            Some(problem) => Err(problem),
            None => Ok(wall),
        }
    };
    let front = with_hole(gable("Front")?, [w / 2.0, hole_at], hole, common);
    let floor = jointed("Floor", &carcass.floor(), common);
    let sides = jointed("Side", &carcass.side(), common).copies(2);
    let mut pieces = vec![floor, front, gable("Back")?, sides];
    pieces.extend(roof_boards(values, common));
    Ok(pieces)
}

/// How long a gable's slope is: the roof leans at 45 degrees, so it is the width over the root of two.
fn slope_of(width: f64) -> f64 {
    width / SQRT_2
}

/// The outline of a wall with its gable on top: the top corners joined by two slopes, each with its tab.
/// Refused when the wall's top corners are not in its outline, in the order a gable needs.
fn gabled(outline: &[P], width: f64, t: f64) -> Result<Vec<P>, MakerProblem> {
    let highest = outline.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
    let on_top = |p: &P| (p[1] - highest).abs() < 1e-9;
    let top_points: Vec<P> = outline.iter().filter(|p| on_top(p)).copied().collect();
    let right_x = top_points.iter().map(|p| p[0]).fold(f64::MIN, f64::max);
    let left_x = top_points.iter().map(|p| p[0]).fold(f64::MAX, f64::min);
    let (right, left) = ([right_x, highest], [left_x, highest]);
    let apex = [(left_x + right_x) / 2.0, highest + (right_x - left_x) / 2.0];
    let near = |p: &P, to: P| (p[0] - to[0]).abs() < 1e-9 && (p[1] - to[1]).abs() < 1e-9;
    let at_right = outline.iter().position(|p| near(p, right));
    let at_left = outline.iter().position(|p| near(p, left));
    let no_gable = MakerProblem::NoRoom { what: "The wall has no top corners to put a gable on" };
    let (Some(from), Some(to)) = (at_right, at_left) else { return Err(no_gable) };
    if to <= from {
        return Err(no_gable);
    }
    let slope = slope_of(width);
    let tab = [slope * TAB_FROM, slope * TAB_TO];
    let mut gabled = outline[..from].to_vec();
    gabled.extend(with_tab(right, apex, tab, t));
    gabled.extend(with_tab(apex, left, tab, t));
    gabled.extend_from_slice(&outline[to..]);
    Ok(gabled)
}

/// The two roof boards: one reaches over the ridge by a board's thickness, so the other ends against it.
fn roof_boards(values: &Values, common: &Common) -> Vec<Piece> {
    let t = common.thickness();
    let (w, d, overhang) = (values.get("width"), values.get("depth"), values.get("overhang"));
    let slope = slope_of(w);
    let length = d + 2.0 * overhang;
    let size = [slope * (TAB_TO - TAB_FROM) + common.play(), t + common.play()];
    let slots_at = [
        [overhang + slope * (TAB_FROM + TAB_TO) / 2.0, overhang + t / 2.0],
        [overhang + slope * (TAB_FROM + TAB_TO) / 2.0, overhang + d - t / 2.0],
    ];
    let board = |name: &'static str, width: f64| {
        let plain = Piece::new(name, rectangle(width, length));
        slots_at.iter().fold(plain, |piece, centre| piece.with_cut(slot(*centre, size, common.relief())))
    };
    vec![board("Roof", overhang + slope), board("Roof Cap", overhang + slope + t)]
}

#[cfg(test)]
mod tests {
    use super::super::made::{bounds, built, named, size_of};
    use super::*;

    #[test]
    fn it_makes_the_box_and_two_roof_boards() {
        let pieces = built(&MAKER, &[]).unwrap();
        let names: Vec<_> = pieces.iter().map(Piece::name).collect();
        assert_eq!(names, ["Floor", "Front", "Back", "Side", "Roof", "Roof Cap"]);
        assert_eq!(named(&pieces, "Side").count(), 2);
    }

    #[test]
    fn the_gable_rises_half_the_width_above_the_walls() {
        let pieces = built(&MAKER, &[("width", 160.0), ("height", 200.0)]).unwrap();
        let (low, high) = bounds(named(&pieces, "Back").outline());
        assert!((high[1] - low[1] - (200.0 + 80.0)).abs() < 1e-6, "{low:?} {high:?}");
    }

    #[test]
    fn only_the_front_has_the_entrance() {
        let pieces = built(&MAKER, &[]).unwrap();
        assert_eq!(named(&pieces, "Front").cuts().len(), 1);
        assert!(named(&pieces, "Back").cuts().is_empty());
        let [wide, tall] = size_of(&named(&pieces, "Front").cuts()[0]);
        assert!((wide - 32.0).abs() < 0.1 && (tall - 32.0).abs() < 0.1, "{wide} {tall}");
    }

    #[test]
    fn each_roof_board_has_a_slot_for_the_tab_of_each_gable() {
        let pieces = built(&MAKER, &[]).unwrap();
        assert_eq!(named(&pieces, "Roof").cuts().len(), 2);
        assert_eq!(named(&pieces, "Roof Cap").cuts().len(), 2);
    }

    #[test]
    fn the_cap_reaches_a_board_further_than_the_roof_and_both_overhang_the_house() {
        let pieces = built(&MAKER, &[("width", 140.0), ("depth", 150.0), ("overhang", 25.0)]).unwrap();
        let (roof, cap) = (size_of(named(&pieces, "Roof").outline()), size_of(named(&pieces, "Roof Cap").outline()));
        assert!((cap[0] - roof[0] - 18.0).abs() < 1e-9);
        assert!((roof[0] - (25.0 + 140.0 / SQRT_2)).abs() < 1e-9, "{roof:?}");
        assert!((roof[1] - 200.0).abs() < 1e-9, "{roof:?}");
    }

    #[test]
    fn a_wall_without_its_top_corners_is_refused_a_gable() {
        let without_corners = [[0.0, 0.0], [100.0, 0.0], [100.0, 50.0], [50.0, 60.0], [0.0, 50.0]];
        let refused = gabled(&without_corners, 100.0, 18.0);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }

    #[test]
    fn a_wall_with_its_top_corners_in_the_wrong_order_is_refused_a_gable() {
        let turned_about = [[0.0, 50.0], [100.0, 50.0], [100.0, 0.0], [0.0, 0.0]];
        let refused = gabled(&turned_about, 100.0, 18.0);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }

    #[test]
    fn a_wall_with_its_top_corners_gets_a_gable() {
        let square = [[0.0, 0.0], [100.0, 0.0], [100.0, 50.0], [0.0, 50.0]];
        let gabled = gabled(&square, 100.0, 18.0).unwrap();
        assert!(gabled.iter().any(|p| (p[0] - 50.0).abs() < 1e-9 && (p[1] - 100.0).abs() < 1e-9), "{gabled:?}");
    }

    #[test]
    fn an_entrance_too_big_for_the_front_is_refused() {
        let refused = built(&MAKER, &[("width", 100.0), ("hole", 60.0)]);
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{refused:?}");
    }
}
