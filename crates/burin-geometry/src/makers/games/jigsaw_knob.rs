//! The knob of a jigsaw piece and the socket it fits in: one shape, drawn once, that every piece's edge is made
//! from. It is a neck and a round head, with every inside corner already rounded to a radius the cutter can
//! cut, so a round cutter going once round a piece makes exactly the outline that was drawn. The neck is wide
//! enough, and the space under the head deep enough, for the cutter to go into the socket and under the head.

use super::tilted_slot::are_apart;
use crate::geom::regions::{grown, loops_of, overlay, shrunk};
use crate::geom::{circle, signed_area, P};
use crate::makers::{Common, MakerProblem};
use i_overlay::core::overlay_rule::OverlayRule;

/// How much bigger than the cutter's radius the rounding of the inside corners is, so the cutter reaches round it.
const ROUND_FACTOR: f64 = 1.05;
/// The smallest rounding, in mm, so a very small cutter doesn't draw thousands of points.
const SMALLEST_ROUND: f64 = 0.3;
/// How much wider the head must be than the neck, for the knob to hold: the head's width over the neck's.
const HEAD_OVER_NECK: f64 = 1.3;
/// How finely the round corners are drawn, in radians of the turn, and how far a grown outline may stray, in mm.
const ARC_STEP: f64 = 0.1;
const SAG: f64 = 0.02;
/// How much more than its drawn area a piece may take where the cutter can't reach, in mm2: what the drawing of the
/// round corners by straight lines leaves.
const UNREACHED_MM2: f64 = 0.5;
/// How far the work goes past the end of the edge, in mm, so nothing there is rounded.
const PAD: f64 = 30.0;

/// Which way a knob stands out of its edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Way {
    /// Out of a level edge, upwards.
    Up,
    Down,
    /// Out of a standing edge, to the right.
    Right,
    Left,
}

/// The knob, drawn on an edge that lies along the first axis from 0 to the piece's size, standing out of it towards
/// the second axis.
pub(super) struct Knob {
    shape: Vec<Vec<P>>,
    size: f64,
    /// How wide the mouth of a socket is, with the play.
    mouth: f64,
}

impl Knob {
    /// The knob for pieces `size` wide: a neck `neck` wide and `neck_length` long, and a round head `head` across.
    /// Refused when the cutter can't go into its socket, or under its head, or the head is hardly wider than the neck,
    /// or the knobs of one piece would run into each other.
    pub(super) fn new(size: f64, neck: f64, head: f64, neck_length: f64, common: &Common) -> Result<Knob, MakerProblem> {
        let (radius, rounding) = (head / 2.0, (common.cutter() / 2.0 * ROUND_FACTOR).max(SMALLEST_ROUND));
        if head < HEAD_OVER_NECK * neck {
            return Err(MakerProblem::NoRoom { what: "The head of a knob is hardly wider than its neck" });
        }
        if neck + common.play() < common.cutter() {
            return Err(MakerProblem::NarrowerThanCutter { what: "The neck of a knob", width: neck + common.play() });
        }
        let head_at = neck_length + radius;
        if (neck / 2.0 + rounding).hypot(head_at - rounding) < radius + rounding {
            let under = head_at - (radius * radius - neck * neck / 4.0).max(0.0).sqrt();
            return Err(MakerProblem::NarrowerThanCutter { what: "The space under a knob", width: under });
        }
        let shape = rounded_knob(size, neck, [size / 2.0, head_at], radius, rounding);
        let knob = Knob { shape, size, mouth: neck + common.play() };
        knob.check_cutter(common)?;
        knob.check_room(common)?;
        Ok(knob)
    }

    /// The knob standing on the edge of a piece that starts at `origin`, going `way`: out of the bottom or top edge of
    /// a cell, or out of its left or right one.
    pub(super) fn placed(&self, origin: P, way: Way) -> Vec<Vec<P>> {
        let put = |p: &P| match way {
            Way::Up => [origin[0] + p[0], origin[1] + p[1]],
            Way::Down => [origin[0] + p[0], origin[1] - p[1]],
            Way::Right => [origin[0] + p[1], origin[1] + p[0]],
            Way::Left => [origin[0] - p[1], origin[1] + p[0]],
        };
        self.shape.iter().map(|loop_| loop_.iter().map(put).collect()).collect()
    }

    /// Refuses a knob or a socket the cutter can't cut: made as a stretch of a piece's edge.
    fn check_cutter(&self, common: &Common) -> Result<(), MakerProblem> {
        let (radius, half_play) = (common.cutter() / 2.0, common.play() / 2.0);
        let stretch = |low: f64, high: f64| vec![[-PAD, low], [self.size + PAD, low], [self.size + PAD, high], [-PAD, high]];
        let with_knob = loops_of(&overlay(&[stretch(-PAD, 0.0)], &self.shape, OverlayRule::Union));
        let with_socket = loops_of(&overlay(&[stretch(0.0, PAD)], &self.shape, OverlayRule::Difference));
        for (what, piece) in [("A knob", with_knob), ("A socket for a knob", with_socket)] {
            let drawn = shrunk(&piece, half_play, ARC_STEP);
            if !cutter_reaches_everywhere(&drawn, radius) {
                return Err(MakerProblem::NarrowerThanCutter { what, width: self.mouth });
            }
        }
        Ok(())
    }

    /// Refuses knobs that stand so far out that the two sockets a piece has, on neighbouring edges, are less than a
    /// cutter's width of wood apart. A piece has a knob and a socket on opposite edges.
    fn check_room(&self, common: &Common) -> Result<(), MakerProblem> {
        let wood = common.cutter();
        let bottom = self.placed([0.0, 0.0], Way::Up).into_iter().flatten().collect::<Vec<P>>();
        let left = self.placed([0.0, 0.0], Way::Right).into_iter().flatten().collect::<Vec<P>>();
        if !are_apart(&bottom, &left, wood) {
            return Err(MakerProblem::NoRoom { what: "The knobs of a piece run into each other" });
        }
        Ok(())
    }
}

/// The knob on an edge along the first axis from 0 to `size`, as the part of the shape above the edge: the neck
/// and the head, joined to the edge and to each other by corners rounded by `rounding`. The head is a circle
/// at `head_at`.
fn rounded_knob(size: f64, neck: f64, head_at: P, radius: f64, rounding: f64) -> Vec<Vec<P>> {
    let middle = size / 2.0;
    let base = vec![[-PAD, -PAD], [size + PAD, -PAD], [size + PAD, 0.0], [-PAD, 0.0]];
    let stem = vec![
        [middle - neck / 2.0, -1.0],
        [middle + neck / 2.0, -1.0],
        [middle + neck / 2.0, head_at[1]],
        [middle - neck / 2.0, head_at[1]],
    ];
    let with_stem = loops_of(&overlay(&[base], &[stem], OverlayRule::Union));
    let whole = loops_of(&overlay(&with_stem, &[circle(head_at, radius)], OverlayRule::Union));
    let rounded = shrunk(&grown(&whole, rounding, false, SAG), rounding, ARC_STEP);
    let above = vec![[-PAD - 1.0, 0.0], [size + PAD + 1.0, 0.0], [size + PAD + 1.0, PAD * 4.0], [-PAD - 1.0, PAD * 4.0]];
    loops_of(&overlay(&rounded, &[above], OverlayRule::Intersect))
}

/// Whether a round cutter of this radius going round the outside of the loops cuts exactly what is drawn: closing it
/// (growing by the radius, then shrinking by it) fills no hollow the cutter can't get into.
pub(super) fn cutter_reaches_everywhere(loops: &[Vec<P>], radius: f64) -> bool {
    let closed = shrunk(&grown(loops, radius, false, SAG), radius, ARC_STEP);
    let (drawn_area, closed_area): (f64, f64) = (loops.iter().map(|l| signed_area(l)).sum(), closed.iter().map(|l| signed_area(l)).sum());
    closed_area - drawn_area <= UNREACHED_MM2
}

#[cfg(test)]
mod tests {
    use super::*;

    fn common(cutter: f64) -> Common {
        Common::new(18.0, cutter, 0.2)
    }

    /// A knob for pieces of 80: the neck 11, the head 21, the neck 8 long.
    fn knob(cutter: f64) -> Result<Knob, MakerProblem> {
        Knob::new(80.0, 11.0, 21.0, 8.0, &common(cutter))
    }

    /// Where the loops cross the level line at this height, along the first axis.
    fn crossings_at(loops: &[Vec<P>], height: f64) -> Vec<f64> {
        let mut found = Vec::new();
        for points in loops {
            for k in 0..points.len() {
                let (a, b) = (points[k], points[(k + 1) % points.len()]);
                if (a[1] - height) * (b[1] - height) < 0.0 {
                    found.push(a[0] + (b[0] - a[0]) * (height - a[1]) / (b[1] - a[1]));
                }
            }
        }
        found
    }

    #[test]
    fn the_knob_stands_out_the_neck_and_the_head() {
        let knob = knob(6.0).unwrap();
        let reach = knob.placed([0.0, 0.0], Way::Up).into_iter().flatten().map(|p| p[1]).fold(0.0, f64::max);
        assert!((reach - (8.0 + 21.0)).abs() < 0.3, "{reach}");
    }

    #[test]
    fn the_neck_is_as_wide_as_asked_and_the_head_wider() {
        let knob = knob(6.0).unwrap();
        let width_at = |height: f64| {
            let crossings = crossings_at(&knob.placed([0.0, 0.0], Way::Up), height);
            crossings.iter().cloned().fold(f64::MIN, f64::max) - crossings.iter().cloned().fold(f64::MAX, f64::min)
        };
        assert!((width_at(6.0) - 11.0).abs() < 0.1, "{}", width_at(6.0));
        assert!((width_at(8.0 + 10.5) - 21.0).abs() < 0.1, "{}", width_at(18.5));
    }

    #[test]
    fn a_cutter_goes_into_the_socket_and_round_the_knob_it_is_made_for() {
        assert!(knob(6.0).is_ok());
        assert!(knob(8.0).is_ok());
    }

    #[test]
    fn a_neck_narrower_than_the_cutter_is_refused_with_its_width() {
        let refused = knob(12.0);
        let Err(MakerProblem::NarrowerThanCutter { width, .. }) = refused else { panic!("{}", refused.is_ok()) };
        assert!((width - 11.2).abs() < 1e-9, "{width}");
    }

    #[test]
    fn a_head_hardly_wider_than_its_neck_is_refused() {
        let refused = Knob::new(80.0, 16.0, 18.0, 8.0, &common(6.0));
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })));
    }

    #[test]
    fn a_space_under_the_head_the_cutter_can_not_go_into_is_refused() {
        let refused = Knob::new(80.0, 11.0, 21.0, 0.5, &common(6.0));
        assert!(matches!(refused, Err(MakerProblem::NarrowerThanCutter { what: "The space under a knob", .. })), "{}", refused.is_ok());
    }

    #[test]
    fn knobs_so_big_that_two_of_a_piece_meet_are_refused() {
        let refused = Knob::new(50.0, 11.0, 21.0, 8.0, &common(6.0));
        assert!(matches!(refused, Err(MakerProblem::NoRoom { .. })), "{}", refused.is_ok());
    }

    #[test]
    fn a_standing_knob_goes_the_other_way_for_each_direction() {
        let knob = knob(6.0).unwrap();
        let points = |way| knob.placed([100.0, 100.0], way).into_iter().flatten().collect::<Vec<P>>();
        let highest = |way| points(way).iter().map(|p| p[1]).fold(f64::MIN, f64::max);
        let lowest = |way| points(way).iter().map(|p| p[1]).fold(f64::MAX, f64::min);
        let furthest_right = |way| points(way).iter().map(|p| p[0]).fold(f64::MIN, f64::max);
        let furthest_left = |way| points(way).iter().map(|p| p[0]).fold(f64::MAX, f64::min);
        assert!(highest(Way::Up) > 125.0 && lowest(Way::Down) < 75.0);
        assert!(furthest_right(Way::Right) > 125.0 && furthest_left(Way::Left) < 75.0);
        assert!(furthest_right(Way::Up) < 100.0 + 80.0 + 1.0 && highest(Way::Right) > 140.0 && highest(Way::Right) < 160.0);
    }
}
