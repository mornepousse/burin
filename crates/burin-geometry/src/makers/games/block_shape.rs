//! The seven shapes of four squares joined edge to edge, as the outline of a block a layer of the board is cut to.

use crate::boxes::outline::straightened;
use crate::geom::regions::{loops_of, overlay};
use crate::geom::P;
use i_overlay::core::overlay_rule::OverlayRule;

/// One of the seven shapes: where its four squares are on a grid, and what its layers and rings are called.
pub(super) struct BlockShape {
    cells: [[i32; 2]; 4],
    solid_name: &'static str,
    ring_name: &'static str,
}

/// The shapes in the order of the choice that names them.
pub(super) const SHAPES: [BlockShape; 7] = [
    BlockShape { cells: [[0, 0], [1, 0], [2, 0], [3, 0]], solid_name: "Straight Layer", ring_name: "Straight Ring" },
    BlockShape { cells: [[0, 0], [1, 0], [2, 0], [0, 1]], solid_name: "L Layer", ring_name: "L Ring" },
    BlockShape { cells: [[0, 0], [1, 0], [2, 0], [2, 1]], solid_name: "Mirrored L Layer", ring_name: "Mirrored L Ring" },
    BlockShape { cells: [[0, 0], [1, 0], [0, 1], [1, 1]], solid_name: "Square Layer", ring_name: "Square Ring" },
    BlockShape { cells: [[0, 0], [1, 0], [1, 1], [2, 1]], solid_name: "S Layer", ring_name: "S Ring" },
    BlockShape { cells: [[0, 0], [1, 0], [2, 0], [1, 1]], solid_name: "T Layer", ring_name: "T Ring" },
    BlockShape { cells: [[1, 0], [2, 0], [0, 1], [1, 1]], solid_name: "Mirrored S Layer", ring_name: "Mirrored S Ring" },
];

impl BlockShape {
    /// What a layer of the shape is called.
    pub(super) fn solid_name(&self) -> &'static str {
        self.solid_name
    }

    /// What a layer of the shape with its middle hollowed out is called.
    pub(super) fn ring_name(&self) -> &'static str {
        self.ring_name
    }

    /// The outline of the shape, anticlockwise, its squares `side` wide, with a point only where it turns.
    pub(super) fn outline(&self, side: f64) -> Vec<P> {
        let squares: Vec<Vec<P>> = self.cells.iter().map(|cell| square(*cell, side)).collect();
        let merged = loops_of(&overlay(&squares, &[], OverlayRule::Subject));
        let outline = merged.into_iter().next().unwrap_or_default();
        straightened(&outline)
    }
}

/// The square at this place of the grid, anticlockwise.
fn square(cell: [i32; 2], side: f64) -> Vec<P> {
    let (x, y) = (f64::from(cell[0]) * side, f64::from(cell[1]) * side);
    vec![[x, y], [x + side, y], [x + side, y + side], [x, y + side]]
}

/// The outline of a shape with square corners moved in by `by` on every side: a corner of 90 or 270 degrees moves
/// along both sides' inward ways.
pub(super) fn moved_in(outline: &[P], by: f64) -> Vec<P> {
    let count = outline.len();
    let inward = |from: P, to: P| {
        let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
        let length = dx.hypot(dy).max(1e-12);
        [-dy / length, dx / length]
    };
    (0..count)
        .map(|k| {
            let (before, here, after) = (outline[(k + count - 1) % count], outline[k], outline[(k + 1) % count]);
            let (first, second) = (inward(before, here), inward(here, after));
            [here[0] + by * (first[0] + second[0]), here[1] + by * (first[1] + second[1])]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::signed_area;

    #[test]
    fn every_shape_is_four_squares_and_turns_anticlockwise() {
        for shape in &SHAPES {
            let outline = shape.outline(10.0);
            assert!((signed_area(&outline) - 400.0).abs() < 1e-6, "{}", shape.solid_name());
        }
    }

    #[test]
    fn the_corners_are_where_the_shape_turns() {
        assert_eq!(SHAPES[0].outline(10.0).len(), 4, "a bar has four corners");
        assert_eq!(SHAPES[3].outline(10.0).len(), 4, "a square has four");
        assert_eq!(SHAPES[1].outline(10.0).len(), 6, "an L has six");
        assert_eq!(SHAPES[5].outline(10.0).len(), 8, "a T has eight");
        assert_eq!(SHAPES[4].outline(10.0).len(), 8, "an S has eight");
    }

    #[test]
    fn the_two_mirrored_pairs_are_each_others_reflections() {
        let area_to_the_left = |outline: &[P]| outline.iter().map(|p| p[0]).fold(f64::MAX, f64::min);
        assert_eq!(area_to_the_left(&SHAPES[1].outline(10.0)), area_to_the_left(&SHAPES[2].outline(10.0)));
        assert_ne!(SHAPES[1].outline(10.0), SHAPES[2].outline(10.0));
    }

    #[test]
    fn moving_in_takes_the_given_width_off_every_side() {
        let moved = moved_in(&SHAPES[3].outline(10.0), 0.5);
        assert!((signed_area(&moved) - 19.0 * 19.0).abs() < 1e-9);
        // An L has a perimeter of 100 and four more corners that turn out than in: 400 - 100 * 0.5 + 4 * 0.25.
        let moved_l = moved_in(&SHAPES[1].outline(10.0), 0.5);
        assert!((signed_area(&moved_l) - 351.0).abs() < 1e-9, "{}", signed_area(&moved_l));
    }
}
