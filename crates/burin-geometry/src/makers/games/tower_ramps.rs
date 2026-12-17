//! The ramps inside a dice tower: boards that slope down from one wall, then the other, so the dice zigzag down
//! and come out at the foot of the front. Each ramp is a flat board with a tab out of each long side. The tab is
//! square to the board it goes through, a side of the tower, whose slot is a rectangle turned by the ramps' angle:
//! the board lies at a slant, nothing is cut at an angle.

use super::tilted_slot::{are_apart, tilted_slot};
use crate::boxes::outline::finished;
use crate::geom::P;
use crate::makers::{Common, MakerProblem, Piece};

/// How far the bottom ramp is held off the floor, in mm.
const FLOOR_CLEARANCE: f64 = 2.0;
/// How wide the gap a die falls through is, in dice.
const FALL_GAP_DICE: f64 = 2.0;
/// How much room is left over a ramp, under the one above, in dice, measured square to the ramp.
const ROOM_DICE: f64 = 1.3;
/// How high the opening at the foot of the front is above the bottom ramp, in dice.
const OPENING_DICE: f64 = 1.6;
/// How much room is left over the top ramp, in dice.
const TOP_ROOM_DICE: f64 = 2.0;
/// The shortest a ramp may run along the floor, in dice.
const SHORTEST_RUN_DICE: f64 = 3.0;
/// How much of its length a ramp's tab takes.
const TAB_SHARE: f64 = 0.5;

/// One ramp as seen from the side of the tower: its top surface goes from the low end to the high end.
#[derive(Debug, Clone, Copy)]
struct Ramp {
    /// Whether it rises towards the back, so its high end is against the back.
    rises_to_back: bool,
    x_low: f64,
    x_high: f64,
    z_low: f64,
}

impl Ramp {
    /// How far the top surface runs along the floor.
    fn run(&self) -> f64 {
        (self.x_high - self.x_low).abs()
    }

    /// From and to along the depth that the top surface covers.
    fn span(&self) -> [f64; 2] {
        [self.x_low.min(self.x_high), self.x_low.max(self.x_high)]
    }

    /// The height of the top surface at `x`, for a slope of `tangent`.
    fn top_at(&self, x: f64, tangent: f64) -> f64 {
        self.z_low + (x - self.x_low).abs() * tangent
    }
}

/// The ramps of a tower and what they ask of its sides.
pub(super) struct Ramps {
    list: Vec<Ramp>,
    angle: f64,
    opening_top: f64,
    common: Common,
    depth: f64,
}

impl Ramps {
    /// The `count` ramps of a tower `depth` deep and `height` high outside, sloping `degrees`, for dice of this side,
    /// the lowest running to the front. The others run most of the way from the back and from the front in turn,
    /// leaving a gap the dice fall through, as high above one another as the tower's height lets them be. Refused when
    /// the tower is too shallow or too short for them.
    pub(super) fn plan(depth: f64, height: f64, count: usize, degrees: f64, die: f64, common: &Common) -> Result<Ramps, MakerProblem> {
        let (t, play, angle) = (common.thickness(), common.play(), degrees.to_radians());
        let (tangent, slant) = (angle.tan(), t * angle.sin());
        let inside = depth - 2.0 * t;
        let run = inside - FALL_GAP_DICE * die - slant - play;
        if run < SHORTEST_RUN_DICE * die {
            return Err(MakerProblem::NoRoom { what: "The tower is too shallow for its ramps" });
        }
        let back_end = depth - t - slant - play;
        let first = Ramp { rises_to_back: true, x_low: slant, x_high: back_end, z_low: t + t * angle.cos() + FLOOR_CLEARANCE };
        let mut list = vec![first];
        for k in 1..count.max(1) {
            let rises_to_back = k % 2 == 0;
            let (x_low, x_high) = if rises_to_back { (back_end - run, back_end) } else { (t + slant + play + run, t + slant + play) };
            let mut ramp = Ramp { rises_to_back, x_low, x_high, z_low: 0.0 };
            // The board is `t` thick square to itself and the room is left square to it too: upright, both are longer.
            ramp.z_low = lowest_above(&list[k - 1], &ramp, (t + ROOM_DICE * die) / angle.cos(), tangent);
            list.push(ramp);
        }
        let opening_top = first.top_at(t, tangent) + OPENING_DICE * die;
        let mut ramps = Ramps { list, angle, opening_top, common: *common, depth };
        ramps.spread_to(height - TOP_ROOM_DICE * die, tangent)?;
        Ok(ramps)
    }

    /// Raises the ramps above the first so the top one's high end is at `limit`, evenly; refused when it is already
    /// higher than that.
    fn spread_to(&mut self, limit: f64, tangent: f64) -> Result<(), MakerProblem> {
        let Some(top) = self.list.last().copied() else { return Ok(()) };
        let reach = top.top_at(top.x_high, tangent);
        if reach > limit {
            return Err(MakerProblem::NoRoom { what: "The tower is too short for its ramps" });
        }
        let steps = self.list.len().saturating_sub(1).max(1) as f64;
        let extra = (limit - reach) / steps;
        for (k, ramp) in self.list.iter_mut().enumerate().skip(1) {
            ramp.z_low += extra * k as f64;
        }
        Ok(())
    }

    /// How high above the floor of the tower the front wall starts: the foot of the front is open under it.
    pub(super) fn opening_top(&self) -> f64 {
        self.opening_top
    }

    /// How long a ramp is along its slope.
    fn length_of(&self, ramp: &Ramp) -> f64 {
        ramp.run() / self.angle.cos()
    }

    /// The slot in a side of the tower for the tab of each ramp, lowest first. Refused when a slot comes within a
    /// cutter's width of the fingers round the side, or of another slot.
    pub(super) fn side_slots(&self) -> Result<Vec<Vec<P>>, MakerProblem> {
        let tangent = self.angle.tan();
        let (t, common) = (self.common.thickness(), &self.common);
        let mut slots: Vec<Vec<P>> = Vec::new();
        for ramp in &self.list {
            let middle = (ramp.x_low + ramp.x_high) / 2.0;
            let up = if ramp.rises_to_back { [-self.angle.sin(), self.angle.cos()] } else { [self.angle.sin(), self.angle.cos()] };
            let centre = [middle - up[0] * t / 2.0, ramp.top_at(middle, tangent) - up[1] * t / 2.0];
            let size = [TAB_SHARE * self.length_of(ramp) + common.play(), t + common.play()];
            let turn = if ramp.rises_to_back { self.angle } else { -self.angle };
            slots.push(tilted_slot(centre, size, turn, common.relief()));
        }
        self.keep_clear(&slots)?;
        Ok(slots)
    }

    /// Refuses slots that run into the fingers round the side or into each other.
    fn keep_clear(&self, slots: &[Vec<P>]) -> Result<(), MakerProblem> {
        let (t, wood) = (self.common.thickness(), self.common.cutter());
        let inside = [[t + wood, self.depth - t - wood], [t + wood, f64::MAX]];
        for slot in slots {
            let in_x = slot.iter().all(|p| p[0] >= inside[0][0] && p[0] <= inside[0][1]);
            let above_floor = slot.iter().all(|p| p[1] >= inside[1][0]);
            if !(in_x && above_floor) {
                return Err(MakerProblem::NoRoom { what: "A ramp's slot runs into the joints of the side" });
            }
        }
        for (k, slot) in slots.iter().enumerate() {
            if slots[k + 1..].iter().any(|other| !are_apart(slot, other, wood)) {
                return Err(MakerProblem::NoRoom { what: "The slots of two ramps run into each other" });
            }
        }
        Ok(())
    }

    /// The bottom ramp and the others, which are all alike: a board across the tower, as wide as it is outside with a
    /// tab out of each long side, a board thick.
    pub(super) fn pieces(&self, width: f64) -> Vec<Piece> {
        let Some(first) = self.list.first() else { return Vec::new() };
        let mut pieces = vec![self.ramp_piece("Bottom Ramp", width, self.length_of(first))];
        if let Some(other) = self.list.get(1) {
            pieces.push(self.ramp_piece("Ramp", width, self.length_of(other)).copies(self.list.len() - 1));
        }
        pieces
    }

    /// A ramp board `length` long, tabs in the middle half of its sides.
    fn ramp_piece(&self, name: &'static str, width: f64, length: f64) -> Piece {
        let t = self.common.thickness();
        let tab = [length * (1.0 - TAB_SHARE) / 2.0, length * (1.0 + TAB_SHARE) / 2.0];
        let outline: Vec<P> = vec![
            [t, 0.0],
            [width - t, 0.0],
            [width - t, tab[0]],
            [width, tab[0]],
            [width, tab[1]],
            [width - t, tab[1]],
            [width - t, length],
            [t, length],
            [t, tab[1]],
            [0.0, tab[1]],
            [0.0, tab[0]],
            [t, tab[0]],
        ];
        Piece::new(name, finished(&outline, self.common.relief()))
    }
}

/// How high the low end of `ramp`, lying over `below`, must be for its underside to clear the top of `below` by `room`
/// all along where the two overlap. The ramp is given with its low end at 0.
fn lowest_above(below: &Ramp, ramp: &Ramp, room: f64, tangent: f64) -> f64 {
    let (from, to) = (below.span(), ramp.span());
    let (start, end) = (from[0].max(to[0]), from[1].min(to[1]));
    let mut lowest = below.z_low + room;
    if start > end {
        return lowest;
    }
    for x in [start, end] {
        let needed = room + below.top_at(x, tangent) - ramp.top_at(x, tangent);
        lowest = lowest.max(needed);
    }
    lowest
}

#[cfg(test)]
mod tests {
    use super::*;

    fn common() -> Common {
        Common::new(18.0, 6.0, 0.2)
    }

    /// The ramps of a 150 deep, 300 high tower at 25 degrees for dice of 16.
    fn plan(count: usize) -> Ramps {
        Ramps::plan(150.0, if count > 3 { 600.0 } else { 300.0 }, count, 25.0, 16.0, &common()).unwrap()
    }

    #[test]
    fn the_ramps_alternate_and_the_lowest_runs_the_whole_depth() {
        let ramps = plan(4);
        let rises: Vec<bool> = ramps.list.iter().map(|r| r.rises_to_back).collect();
        assert_eq!(rises, [true, false, true, false]);
        assert!(ramps.list[0].run() > 1.5 * ramps.list[1].run());
        assert!((ramps.list[1].run() - ramps.list[2].run()).abs() < 1e-9);
    }

    #[test]
    fn each_ramp_leaves_the_room_asked_over_the_one_below() {
        let ramps = plan(3);
        let tangent = 25f64.to_radians().tan();
        for pair in ramps.list.windows(2) {
            let (below, above) = (pair[0], pair[1]);
            let span = [below.span()[0].max(above.span()[0]), below.span()[1].min(above.span()[1])];
            for x in span {
                let upright = above.top_at(x, tangent) - 18.0 / 25f64.to_radians().cos() - below.top_at(x, tangent);
                // Square to the ramp the room is shorter than upright, by the cosine of its slope.
                let square_to_the_ramp = upright * 25f64.to_radians().cos();
                assert!(square_to_the_ramp >= ROOM_DICE * 16.0 - 1e-6, "{square_to_the_ramp} at {x}");
                assert!(square_to_the_ramp >= 16.0, "a die of 16 doesn't pass: {square_to_the_ramp} at {x}");
            }
        }
    }

    #[test]
    fn the_room_between_ramps_is_a_die_square_to_the_ramp_at_the_steepest_slope_too() {
        for degrees in [15.0, 25.0, 40.0] {
            let ramps = Ramps::plan(150.0, 900.0, 3, degrees, 16.0, &common()).unwrap();
            let angle = f64::to_radians(degrees);
            for pair in ramps.list.windows(2) {
                let (below, above) = (pair[0], pair[1]);
                let span = [below.span()[0].max(above.span()[0]), below.span()[1].min(above.span()[1])];
                for x in span {
                    let upright = above.top_at(x, angle.tan()) - 18.0 / angle.cos() - below.top_at(x, angle.tan());
                    assert!(upright * angle.cos() >= 16.0, "{degrees} degrees: {} at {x}", upright * angle.cos());
                }
            }
        }
    }

    #[test]
    fn the_top_ramp_leaves_room_for_the_dice_to_come_in() {
        let ramps = plan(3);
        let top = ramps.list[2];
        let reach = top.top_at(top.x_high, 25f64.to_radians().tan());
        assert!((300.0 - reach - TOP_ROOM_DICE * 16.0).abs() < 1e-6, "{reach}");
    }

    #[test]
    fn a_tower_too_short_or_too_shallow_is_refused() {
        let short = Ramps::plan(150.0, 150.0, 3, 25.0, 16.0, &common());
        assert!(matches!(short, Err(MakerProblem::NoRoom { .. })));
        let shallow = Ramps::plan(100.0, 300.0, 3, 25.0, 16.0, &common());
        assert!(matches!(shallow, Err(MakerProblem::NoRoom { .. })));
    }

    #[test]
    fn there_is_one_slot_for_each_ramp_and_they_keep_clear_of_each_other() {
        let slots = plan(3).side_slots().unwrap();
        assert_eq!(slots.len(), 3);
    }

    #[test]
    fn the_ramp_pieces_are_the_width_of_the_tower_with_a_tab_each_side() {
        let pieces = plan(3).pieces(120.0);
        assert_eq!(pieces.iter().map(|p| (p.name(), p.count())).collect::<Vec<_>>(), [("Bottom Ramp", 1), ("Ramp", 2)]);
        assert_eq!(pieces[1].size()[0], 120.0);
    }
}
