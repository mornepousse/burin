//! A box with a lid that lifts off, cut flat: a floor and four walls jointed with fingers, open at the top, a lid
//! plate as big as the box, and a rim glued under the lid that goes inside the walls and keeps it from sliding.

use crate::geom::rect;
use crate::makers::home::carcass::Carcass;
use crate::makers::joints::jointed;
use crate::makers::storage::holes::with_hole;
use crate::makers::{Common, MakerProblem, Piece};

/// How much room the rim leaves between itself and the walls, in mm, before the joints' play.
const RIM_ROOM: f64 = 0.5;
/// How wide the rim is, in mm: the wood left round its window.
const RIM_WIDTH: f64 = 14.0;

/// The box and its lid. The sizes are the outside ones.
pub(super) struct LidBox {
    carcass: Carcass,
    size: [f64; 3],
    common: Common,
}

impl LidBox {
    /// A box `size` wide, deep and high, refused when a length is too short for the board or its fingers too
    /// narrow for the cutter.
    pub(super) fn new(size: [f64; 3], common: &Common) -> Result<LidBox, MakerProblem> {
        let carcass = Carcass::new(size, true, common)?;
        Ok(LidBox { carcass, size, common: *common })
    }

    /// The width and depth of the room inside the walls.
    pub(super) fn inside(&self) -> [f64; 2] {
        let t = self.common.thickness();
        [self.size[0] - 2.0 * t, self.size[1] - 2.0 * t]
    }

    /// The floor, the two walls across the width and the two sides.
    pub(super) fn walls(&self) -> Vec<Piece> {
        let common = &self.common;
        let floor = jointed("Floor", &self.carcass.floor(), common);
        let wall = jointed("Wall", &self.carcass.wall(), common).copies(2);
        let side = jointed("Side", &self.carcass.side(), common).copies(2);
        vec![floor, wall, side]
    }

    /// The lid: a plate as big as the box, with a hole to lift it by when `grip` is more than 0.
    pub(super) fn lid(&self, grip: f64) -> Piece {
        let (width, depth) = (self.size[0], self.size[1]);
        let plate = Piece::new("Lid", rect([width / 2.0, depth / 2.0], width, depth, 0.0));
        if grip > 0.0 {
            return with_hole(plate, [width / 2.0, depth / 2.0], grip, &self.common);
        }
        plate
    }

    /// How far the rim is from the walls all round, in mm.
    pub(super) fn rim_room(&self) -> f64 {
        RIM_ROOM + self.common.play()
    }

    /// The rim: a frame that goes inside the walls, glued under the lid. Its window is cut out, so the machinable
    /// check refuses a window the cutter doesn't go into.
    pub(super) fn rim(&self) -> Piece {
        let [inside_width, inside_depth] = self.inside();
        let room = self.rim_room();
        let (width, depth) = (inside_width - 2.0 * room, inside_depth - 2.0 * room);
        let frame = Piece::new("Lid Rim", rect([width / 2.0, depth / 2.0], width, depth, 0.0));
        let window = rect([width / 2.0, depth / 2.0], width - 2.0 * RIM_WIDTH, depth - 2.0 * RIM_WIDTH, 0.0);
        frame.with_cut(window)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::makers::games::made::size_of;

    fn common() -> Common {
        Common::new(18.0, 6.0, 0.2)
    }

    #[test]
    fn the_box_has_a_floor_two_walls_and_two_sides() {
        let lid_box = LidBox::new([140.0, 120.0, 80.0], &common()).unwrap();
        let names: Vec<_> = lid_box.walls().iter().map(|p| (p.name(), p.count())).collect();
        assert_eq!(names, [("Floor", 1), ("Wall", 2), ("Side", 2)]);
    }

    #[test]
    fn the_lid_is_as_big_as_the_box_and_the_rim_goes_inside_the_walls() {
        let lid_box = LidBox::new([140.0, 120.0, 80.0], &common()).unwrap();
        assert_eq!(size_of(lid_box.lid(0.0).outline()), [140.0, 120.0]);
        let [rim_width, rim_depth] = size_of(lid_box.rim().outline());
        let [inside_width, inside_depth] = lid_box.inside();
        assert!(rim_width < inside_width && rim_depth < inside_depth);
        assert!((inside_width - rim_width - 2.0 * lid_box.rim_room()).abs() < 1e-9);
    }

    #[test]
    fn a_grip_hole_is_cut_in_the_middle_of_the_lid() {
        let lid_box = LidBox::new([140.0, 120.0, 80.0], &common()).unwrap();
        assert_eq!(lid_box.lid(24.0).cuts().len(), 1);
        assert!(lid_box.lid(0.0).cuts().is_empty());
    }

    #[test]
    fn a_box_too_short_for_its_board_is_refused() {
        let refused = LidBox::new([140.0, 120.0, 30.0], &common());
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{}", refused.is_ok());
    }
}
