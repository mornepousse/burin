//! The shape of a box seen from above whose walls meet at angles other than a right angle: a convex polygon drawn
//! along the inside faces of its walls, anticlockwise.
//!
//! A flat cut can't mitre two boards at an angle, so the walls here stand on their own, square ended, side by side:
//! at each corner the two ends touch at the inside corner and a wedge is left open on the outside. Its width is
//! [`Footprint::corner_gap`].

use crate::geom::{signed_area, P};
use std::f64::consts::{PI, TAU};

/// A convex polygon, anticlockwise: the inside faces of the walls, each side one wall.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Footprint {
    corners: Vec<P>,
}

impl Footprint {
    /// The polygon with `sides` equal sides whose corners are `radius` from its middle.
    pub(super) fn regular(sides: usize, radius: f64) -> Footprint {
        let corner = |k: usize| {
            let angle = TAU * k as f64 / sides as f64;
            [radius * angle.cos(), radius * angle.sin()]
        };
        Footprint { corners: (0..sides).map(corner).collect() }
    }

    /// The polygon of `2 * per_end + 2` sides all turning the same angle, as a regular one does, but with its two
    /// opposite sides along the x axis `long` mm long and every other side `end` mm long: a rectangle with its
    /// two ends cut into `per_end` sides each.
    pub(super) fn elongated(long: f64, end: f64, per_end: usize) -> Footprint {
        let sides = 2 * per_end + 2;
        let turn = TAU / sides as f64;
        let mut lengths = vec![long];
        lengths.extend(std::iter::repeat_n(end, per_end));
        lengths.push(long);
        lengths.extend(std::iter::repeat_n(end, per_end));
        let mut corners = Vec::with_capacity(sides);
        let (mut at, mut heading) = ([0.0, 0.0], 0.0_f64);
        for length in lengths {
            corners.push(at);
            at = [at[0] + length * heading.cos(), at[1] + length * heading.sin()];
            heading += turn;
        }
        Footprint { corners }
    }

    /// How many sides, which is how many walls.
    pub(super) fn sides(&self) -> usize {
        self.corners.len()
    }

    /// The length of side `i`, from its corner to the next.
    pub(super) fn length(&self, i: usize) -> f64 {
        let (a, b) = (self.corners[i], self.corners[(i + 1) % self.corners.len()]);
        (b[0] - a[0]).hypot(b[1] - a[1])
    }

    /// The angle the walls turn through at each corner, in radians: the same at every corner of these polygons.
    #[cfg(test)]
    pub(super) fn turn(&self) -> f64 {
        TAU / self.sides() as f64
    }

    /// How wide the open wedge is at the outside of each corner, in mm, for walls `t` thick: their square ends
    /// touch at the inside corner and part by this much on the outer face.
    #[cfg(test)]
    pub(super) fn corner_gap(&self, t: f64) -> f64 {
        2.0 * t * (self.turn() / 2.0).sin()
    }

    /// How wide the polygon is along x and along y, between its farthest corners.
    pub(super) fn extent(&self) -> [f64; 2] {
        let (low, high) = bounds(&self.corners);
        [high[0] - low[0], high[1] - low[1]]
    }

    /// The same polygon moved so that, grown by `by` on every side, it starts at the origin.
    pub(super) fn moved_to_origin(&self, by: f64) -> Footprint {
        let (low, _) = bounds(&self.grown(by));
        Footprint { corners: self.corners.iter().map(|c| [c[0] - low[0], c[1] - low[1]]).collect() }
    }

    /// The outline of the polygon with each side moved `by` mm outwards, anticlockwise.
    pub(super) fn grown(&self, by: f64) -> Vec<P> {
        let n = self.corners.len();
        let out = |i: usize| {
            let (a, b) = (self.corners[i], self.corners[(i + 1) % n]);
            let length = (b[0] - a[0]).hypot(b[1] - a[1]);
            [(b[1] - a[1]) / length, -(b[0] - a[0]) / length]
        };
        let grown_corner = |i: usize| {
            let (before, after) = (out((i + n - 1) % n), out(i));
            let along = 1.0 + before[0] * after[0] + before[1] * after[1];
            [self.corners[i][0] + by * (before[0] + after[0]) / along, self.corners[i][1] + by * (before[1] + after[1]) / along]
        };
        (0..n).map(grown_corner).collect()
    }

    /// The rectangle of the board lying on side `i`, as a hole going clockwise: from `along[0]` to `along[1]` mm
    /// from the side's first corner, and from `across[0]` to `across[1]` mm outwards from the inside face.
    pub(super) fn band(&self, i: usize, along: [f64; 2], across: [f64; 2]) -> Vec<P> {
        let n = self.corners.len();
        let (a, b) = (self.corners[i], self.corners[(i + 1) % n]);
        let length = self.length(i);
        let (u, out) = ([(b[0] - a[0]) / length, (b[1] - a[1]) / length], [(b[1] - a[1]) / length, -(b[0] - a[0]) / length]);
        let at = |s: f64, c: f64| [a[0] + u[0] * s + out[0] * c, a[1] + u[1] * s + out[1] * c];
        let mut points = vec![at(along[0], across[0]), at(along[1], across[0]), at(along[1], across[1]), at(along[0], across[1])];
        if signed_area(&points) > 0.0 {
            points.reverse();
        }
        points
    }
}

/// The lowest and highest corner of the box round some points.
fn bounds(points: &[P]) -> (P, P) {
    let mut low = [f64::MAX; 2];
    let mut high = [f64::MIN; 2];
    for p in points {
        for axis in 0..2 {
            low[axis] = low[axis].min(p[axis]);
            high[axis] = high[axis].max(p[axis]);
        }
    }
    (low, high)
}

/// The width of the shape of `per_end` sides at each end when its long sides have no length: what the two ends take
/// of the whole length. The length of the long sides is the wanted length less this.
pub(super) fn ends_take(end: f64, per_end: usize) -> f64 {
    Footprint::elongated(0.0, end, per_end).extent()[0]
}

/// The length of the sides of the end of a rectangle `depth` across whose ends are cut into `per_end` sides.
pub(super) fn end_side(depth: f64, per_end: usize) -> f64 {
    depth * (PI / (2 * per_end + 2) as f64).tan()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_regular_polygon_has_equal_sides_and_turns_by_a_whole_share_of_a_turn() {
        let octagon = Footprint::regular(8, 90.0);
        assert_eq!(octagon.sides(), 8);
        for i in 0..8 {
            assert!((octagon.length(i) - 2.0 * 90.0 * (PI / 8.0).sin()).abs() < 1e-9);
        }
        assert!((octagon.turn() - PI / 4.0).abs() < 1e-12);
    }

    #[test]
    fn the_wedge_on_the_outside_of_a_corner_is_what_two_square_ends_leave() {
        // The two walls end square at the inside corner: their outer faces end a board's thickness out from it, each
        // along its own normal, and the distance between those two points is the wedge.
        let octagon = Footprint::regular(8, 90.0);
        let corner = octagon.corners[1];
        let before = octagon.band(0, [0.0, octagon.length(0)], [0.0, 18.0]);
        let after = octagon.band(1, [0.0, octagon.length(1)], [0.0, 18.0]);
        let near = |points: &[P]| points.iter().copied().filter(|p| (p[0] - corner[0]).hypot(p[1] - corner[1]) > 1.0).count();
        assert_eq!((near(&before), near(&after)), (3, 3), "each band has one point at the corner");
        let outer = |points: &[P]| {
            let at_corner = |p: &&P| (p[0] - corner[0]).hypot(p[1] - corner[1]) > 1.0 && (p[0] - corner[0]).hypot(p[1] - corner[1]) < 18.5;
            points.iter().find(at_corner).copied().unwrap_or(corner)
        };
        let (a, b) = (outer(&before), outer(&after));
        let gap = (a[0] - b[0]).hypot(a[1] - b[1]);
        assert!((gap - octagon.corner_gap(18.0)).abs() < 1e-9, "{gap} {}", octagon.corner_gap(18.0));
        assert!((octagon.corner_gap(18.0) - 2.0 * 18.0 * (PI / 8.0).sin()).abs() < 1e-9);
    }

    #[test]
    fn growing_a_polygon_moves_every_side_out_by_the_same_distance() {
        let square = Footprint::regular(4, 50.0);
        let grown = square.grown(10.0);
        // Its sides were 70.71 long; grown they are 20 longer.
        let side = (grown[1][0] - grown[0][0]).hypot(grown[1][1] - grown[0][1]);
        assert!((side - (square.length(0) + 20.0)).abs() < 1e-9, "{side}");
        assert!(signed_area(&grown) > 0.0);
    }

    #[test]
    fn the_elongated_polygon_closes_on_itself_and_is_as_long_as_asked() {
        let end = end_side(100.0, 5);
        let long = 200.0 - ends_take(end, 5);
        let shape = Footprint::elongated(long, end, 5);
        assert_eq!(shape.sides(), 12);
        let [width, depth] = shape.extent();
        assert!((width - 200.0).abs() < 1e-6, "{width}");
        assert!((depth - 100.0).abs() < 1e-6, "{depth}");
    }

    #[test]
    fn a_band_on_a_side_is_a_clockwise_rectangle_outside_the_inside_face() {
        let octagon = Footprint::regular(8, 90.0).moved_to_origin(30.0);
        let band = octagon.band(0, [10.0, 30.0], [-0.1, 18.1]);
        assert_eq!(band.len(), 4);
        assert!(signed_area(&band) < 0.0);
        let area = signed_area(&band).abs();
        assert!((area - 20.0 * 18.2).abs() < 1e-6, "{area}");
    }
}
