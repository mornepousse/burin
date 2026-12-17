//! A box whose four corners are different heights: each wall slopes from the height of one corner to the height of the
//! next, in a straight cut, and every corner has its own fingers.
//!
//! There is no lid: with corners at four heights the top is not a flat plane, and a flat board can't close it.

use crate::boxes::edge::{Edge, EdgeSide};
use crate::geom::P;
use crate::makers::home::carcass::fingers;
use crate::makers::joints::{board_fits, gaps_fit, jointed, jointed_trimmed};
use crate::makers::storage::trimmed::below;
use crate::makers::{Assembly, Common, Family, Joints, Maker, MakerProblem, Piece, Setting, Values};

/// The names of the four walls, from the front, anticlockwise seen from above: the front, the right side, the back and
/// the left side.
const WALLS: [&str; 4] = ["Front", "Right Side", "Back", "Left Side"];

/// The settings; lengths in mm, the outside of the walls. The corners are named from above: the front left one, then
/// anticlockwise.
const SETTINGS: &[Setting] = &[
    Setting::length("width", "Width", 200.0, 80.0, 1000.0),
    Setting::length("depth", "Depth", 150.0, 80.0, 1000.0),
    Setting::length("height_0", "Height at the front left corner", 80.0, 80.0, 600.0),
    Setting::length("height_1", "Height at the front right corner", 100.0, 80.0, 600.0),
    Setting::length("height_2", "Height at the back right corner", 140.0, 80.0, 600.0),
    Setting::length("height_3", "Height at the back left corner", 110.0, 80.0, 600.0),
];

/// The model, as the catalogue lists it.
pub(in crate::makers) const MAKER: Maker = Maker {
    key: "uneven_box",
    family: Family::Boxes,
    name: "Box with Uneven Heights",
    about: "A box open at the top whose four corners are different heights: each wall slopes from one corner to the next.",
    settings: SETTINGS,
    joints: Joints::Fingers,
    stackable: false,
    assembly: Assembly::glued(),
    build,
};

/// The floor and the four walls, each wall different.
fn build(values: &Values, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
    let t = common.thickness();
    let (width, depth) = (values.get("width"), values.get("depth"));
    let heights = [values.get("height_0"), values.get("height_1"), values.get("height_2"), values.get("height_3")];
    board_fits(&[width, depth, heights[0], heights[1], heights[2], heights[3]], common)?;
    let (x, y) = (fingers(width, common)?, fingers(depth, common)?);
    let mut corners = Vec::with_capacity(4);
    for height in heights {
        corners.push(fingers(height, common)?);
    }
    let mut jointed_edges = vec![x, y];
    jointed_edges.extend(corners.iter().copied());
    gaps_fit(&jointed_edges, common)?;
    let (keeps, gives) = (EdgeSide::Keeps, EdgeSide::Gives);
    let floor = [x.side(gives), y.side(keeps), x.side(gives), y.side(keeps)];
    let mut pieces = vec![jointed("Floor", &floor, common)];
    for i in 0..4 {
        // The walls across the width keep the corners; the sides give them.
        let (across, along, side) = if i % 2 == 0 { (x, x.length(), keeps) } else { (y, y.length(), gives) };
        let (low, high) = (heights[i], heights[(i + 1) % 4]);
        let tall = low.max(high);
        let left = corners[i].side(side).extended(tall - low, 0.0);
        let right = corners[(i + 1) % 4].side(side).extended(0.0, tall - high);
        let bottom = if i % 2 == 0 { across.side(keeps) } else { across.side(gives) };
        let edges = [bottom, right, Edge::plain(along, t), left];
        pieces.push(jointed_trimmed(WALLS[i], &edges, common, |outline| below(outline, &slope(along, [low, high], t))));
    }
    Ok(pieces)
}

/// The top of a wall `length` long between two corners of these heights, left and right: level over each corner's
/// board and straight between, so that no spur of the corner's fingers stands above its neighbour.
fn slope(length: f64, [left, right]: [f64; 2], t: f64) -> Vec<P> {
    vec![[0.0, left], [t, left], [length - t, right], [length, right]]
}

#[cfg(test)]
mod tests {
    use super::super::made::{built, named, size_of, top_at};
    use super::*;
    use crate::makers::find;
    use crate::makers::tests::fingers::{fingers_at, interlock};

    #[test]
    fn it_is_in_the_catalogue() {
        assert!(find("uneven_box").is_some_and(|m| m.family == Family::Boxes));
    }

    #[test]
    fn it_has_a_floor_and_four_different_walls() {
        let pieces = built(&MAKER, &[]).unwrap();
        assert_eq!(pieces.iter().map(Piece::name).collect::<Vec<_>>(), ["Floor", "Front", "Right Side", "Back", "Left Side"]);
        assert!(pieces.iter().all(|p| p.count() == 1));
    }

    #[test]
    fn every_corner_is_the_height_asked_on_both_walls_that_meet_there() {
        let pieces = built(&MAKER, &[]).unwrap();
        let heights = [80.0, 100.0, 140.0, 110.0];
        let walls = [("Front", 200.0), ("Right Side", 150.0), ("Back", 200.0), ("Left Side", 150.0)];
        for (i, (name, length)) in walls.iter().enumerate() {
            let wall = named(&pieces, name);
            // Next to the board of each corner the top is within half a millimetre of the corner's height: the fingers
            // stop a play short of the board, and the slope is gentle there.
            let (left, right) = (top_at(wall.outline(), 18.5), top_at(wall.outline(), length - 18.5));
            assert!((left - heights[i]).abs() < 0.5, "{name} left: {left}");
            assert!((right - heights[(i + 1) % 4]).abs() < 0.5, "{name} right: {right}");
        }
    }

    #[test]
    fn the_top_of_a_wall_is_straight_between_its_corners() {
        let pieces = built(&MAKER, &[]).unwrap();
        let wall = named(&pieces, "Right Side");
        // 100 at the front, 140 at the back, 150 long, level for a board at each end.
        let line = |x: f64| 100.0 + (x.clamp(18.0, 132.0) - 18.0) * 40.0 / 114.0;
        assert!(wall.outline().iter().all(|p| p[1] <= line(p[0]) + 1e-3), "nothing above the slope");
        assert!(wall.outline().iter().any(|p| (p[1] - line(p[0])).abs() < 1e-3 && p[0] > 18.0 && p[0] < 132.0), "and the slope is cut");
    }

    #[test]
    fn a_wall_is_as_tall_as_its_higher_corner() {
        let pieces = built(&MAKER, &[]).unwrap();
        let (right, front) = (size_of(named(&pieces, "Right Side").outline()), size_of(named(&pieces, "Front").outline()));
        assert!((right[0] - 150.0).abs() < 1e-9 && (right[1] - 140.0).abs() < 0.1, "{right:?}");
        assert!((front[0] - 200.0).abs() < 1e-9 && (front[1] - 100.0).abs() < 0.1, "{front:?}");
    }

    #[test]
    fn the_walls_that_meet_at_a_corner_have_their_fingers_facing_from_the_floor_up_to_the_lower_wall_top() {
        let pieces = built(&MAKER, &[("height_0", 300.0), ("height_1", 300.0), ("height_2", 300.0), ("height_3", 300.0)]).unwrap();
        // Front's right edge and the right side's left edge: the corner at the front right.
        let (front, right) = (named(&pieces, "Front"), named(&pieces, "Right Side"));
        interlock(&fingers_at(front.outline(), 0, 200.0), &fingers_at(right.outline(), 0, 0.0), [0.0, 300.0], 0.2);
    }

    #[test]
    fn a_sloping_corner_keeps_its_fingers_up_to_the_height_of_the_corner() {
        let pieces = built(&MAKER, &[("height_1", 100.0), ("height_2", 200.0)]).unwrap();
        let (front, right) = (named(&pieces, "Front"), named(&pieces, "Right Side"));
        let at_corner = |wall: &Piece, level: f64| fingers_at(wall.outline(), 0, level);
        // The corner is 100 high: both walls' fingers there stop under it.
        let (a, b) = (at_corner(front, 200.0), at_corner(right, 0.0));
        assert!(a.last().unwrap()[1] <= 100.0 + 1e-6 && b.last().unwrap()[1] <= 100.0 + 1e-6, "{a:?} {b:?}");
    }

    #[test]
    fn a_corner_too_low_for_fingers_the_cutter_can_cut_is_refused() {
        let refused = built(&MAKER, &[("height_0", 80.0)]);
        // 80 mm is the lowest the model allows, and it builds.
        assert!(refused.is_ok(), "{refused:?}");
        let thick = MAKER.pieces(&Values::starting(SETTINGS), &Common::new(36.0, 6.0, 0.2));
        assert!(matches!(thick, Err(MakerProblem::NoRoom { .. })), "{thick:?}");
    }
}
