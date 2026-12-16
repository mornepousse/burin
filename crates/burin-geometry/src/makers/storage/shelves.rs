//! Plates standing level inside a box, each held by a tab through a slot in every wall it meets.

use super::slot::{slots_at_levels, with_cuts};
use super::tabbed::{Side, Tabbed};
use super::walls::Walls;
use crate::makers::{Common, MakerProblem, Piece};

/// How much of the stretch between two walls a tab takes, as a share of it.
const TAB_SHARE: f64 = 1.0 / 3.0;

/// The plates of a box `width` wide and `depth` deep outside, with or without a wall at the front.
#[derive(Clone, Copy, Debug)]
pub(super) struct Shelves {
    width: f64,
    depth: f64,
    front_wall: bool,
}

impl Shelves {
    pub(super) fn new(width: f64, depth: f64, front_wall: bool) -> Shelves {
        Shelves { width, depth, front_wall }
    }

    /// How far along the depth the body of a plate starts and ends, from the front of the box.
    fn body_depth(&self, t: f64) -> [f64; 2] {
        [if self.front_wall { t } else { 0.0 }, self.depth - t]
    }

    /// How long a tab is, along the width and along the depth.
    fn tab_lengths(&self, t: f64) -> [f64; 2] {
        let [from, to] = self.body_depth(t);
        [(self.width - 2.0 * t) * TAB_SHARE, (to - from) * TAB_SHARE]
    }

    /// The plate: its body between the walls, a tab in the middle of each side that meets a wall. Drawn
    /// as the box is: across by the width, up by the depth from the front.
    pub(super) fn plate(&self, name: &'static str, common: &Common) -> Piece {
        let t = common.thickness();
        let [from, to] = self.body_depth(t);
        let [tab_x, tab_y] = self.tab_lengths(t);
        let (middle_x, middle_y) = ((self.width - 2.0 * t) / 2.0, (to - from) / 2.0);
        let mut plate = Tabbed::new(self.width - 2.0 * t, to - from)
            .tab(Side::Left, middle_y - tab_y / 2.0, middle_y + tab_y / 2.0, t)
            .tab(Side::Right, middle_y - tab_y / 2.0, middle_y + tab_y / 2.0, t)
            .tab(Side::Top, middle_x - tab_x / 2.0, middle_x + tab_x / 2.0, t);
        if self.front_wall {
            plate = plate.tab(Side::Bottom, middle_x - tab_x / 2.0, middle_x + tab_x / 2.0, t);
        }
        Piece::new(name, plate.outline(common.relief()))
    }

    /// Refuses plates whose underside `levels` leave the slots in a box `height` tall too near each other, the floor
    /// or the rim for the cutter to go between.
    pub(super) fn fit(&self, levels: &[f64], height: f64, common: &Common) -> Result<(), MakerProblem> {
        let (t, cutter) = (common.thickness(), common.cutter());
        let mut sorted = levels.to_vec();
        sorted.sort_by(f64::total_cmp);
        let crowded = sorted.windows(2).any(|pair| pair[1] - pair[0] < t + common.play() + cutter);
        let first_low = sorted.first().is_some_and(|l| *l < t + cutter);
        let last_high = sorted.last().is_some_and(|l| l + t + common.play() > height - cutter);
        if crowded || first_low || last_high {
            return Err(MakerProblem::NoRoom { what: "The shelves don't fit in the box" });
        }
        Ok(())
    }

    /// The walls with a slot for the tab of a plate whose underside is at each of `levels`, up from the
    /// bottom of the box.
    pub(super) fn slots(&self, walls: Walls, levels: &[f64], common: &Common) -> Walls {
        let t = common.thickness();
        let [from, to] = self.body_depth(t);
        let [tab_x, tab_y] = self.tab_lengths(t);
        let (ends, sides) =
            (slots_at_levels(self.width / 2.0, tab_x, levels, common), slots_at_levels((from + to) / 2.0, tab_y, levels, common));
        walls.on_ends(with_cuts(ends)).on_side(with_cuts(sides))
    }
}
