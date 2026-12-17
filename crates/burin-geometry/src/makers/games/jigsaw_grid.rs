//! The grid of a jigsaw puzzle: each piece is a square with a knob standing out of some of its edges and a socket
//! cut into the others, alternating so every knob has its socket in the piece beside it. Each piece is drawn as a
//! whole outline, a little in from the grid by half the play, so the pieces fit with the play between them.

use super::jigsaw_knob::{Knob, Way};
use crate::geom::regions::{loops_of, overlay, shrunk};
use crate::geom::{signed_area, P};
use crate::makers::MakerProblem;
use i_overlay::core::overlay_rule::OverlayRule;

/// How finely the round corners of a piece are drawn, in radians of the turn.
const ARC_STEP: f64 = 0.1;

/// Knobs or sockets, each as the loops of its shape.
type Shapes = Vec<Vec<Vec<P>>>;

/// The pieces of a puzzle: how many, how big, and the knob they share.
pub(super) struct Grid {
    columns: usize,
    rows: usize,
    size: f64,
    knob: Knob,
    half_play: f64,
}

impl Grid {
    pub(super) fn new(columns: usize, rows: usize, size: f64, knob: Knob, play: f64) -> Grid {
        Grid { columns, rows, size, knob, half_play: play.max(0.0) / 2.0 }
    }

    /// The way the knob stands out of a level edge in this column: up, or down, by turns from one column to the next,
    /// so each piece has a knob on one of its top and bottom edges and a socket on the other.
    fn level_way(&self, column: usize) -> Way {
        if column.is_multiple_of(2) {
            Way::Up
        } else {
            Way::Down
        }
    }

    /// The way the knob stands out of an upright edge in this row: to the right, or to the left, by turns from one row
    /// to the next.
    fn upright_way(&self, row: usize) -> Way {
        if row.is_multiple_of(2) {
            Way::Right
        } else {
            Way::Left
        }
    }

    /// The outline of the piece in this column and row, in its place in the puzzle, anticlockwise.
    pub(super) fn piece(&self, column: usize, row: usize) -> Result<Vec<P>, MakerProblem> {
        let (own, loses) = self.knobs_of(column, row);
        let (x, y, s) = (column as f64 * self.size, row as f64 * self.size, self.size);
        let square = vec![[x, y], [x + s, y], [x + s, y + s], [x, y + s]];
        let mut region = vec![square];
        for knob in own {
            region = loops_of(&overlay(&region, &knob, OverlayRule::Union));
        }
        for socket in loses {
            region = loops_of(&overlay(&region, &socket, OverlayRule::Difference));
        }
        let drawn = shrunk(&region, self.half_play, ARC_STEP);
        let largest = drawn.into_iter().max_by(|a, b| signed_area(a).total_cmp(&signed_area(b)));
        largest.filter(|outline| outline.len() >= 3).ok_or(MakerProblem::NoRoom { what: "A piece of the puzzle is left with no shape" })
    }

    /// The knobs standing out of this piece and the sockets in it, each as the loops of its shape in the puzzle.
    fn knobs_of(&self, column: usize, row: usize) -> (Shapes, Shapes) {
        let s = self.size;
        let (mut gains, mut losses) = (Vec::new(), Vec::new());
        let mut sort = |way: Way, is_up_or_right: bool, shape: Vec<Vec<P>>| {
            let stands_out_of_this_piece = matches!(way, Way::Up | Way::Right) == is_up_or_right;
            if stands_out_of_this_piece {
                gains.push(shape);
            } else {
                losses.push(shape);
            }
        };
        if row + 1 < self.rows {
            let way = self.level_way(column);
            sort(way, true, self.knob.placed([column as f64 * s, (row + 1) as f64 * s], way));
        }
        if row > 0 {
            let way = self.level_way(column);
            sort(way, false, self.knob.placed([column as f64 * s, row as f64 * s], way));
        }
        if column + 1 < self.columns {
            let way = self.upright_way(row);
            sort(way, true, self.knob.placed([(column + 1) as f64 * s, row as f64 * s], way));
        }
        if column > 0 {
            let way = self.upright_way(row);
            sort(way, false, self.knob.placed([column as f64 * s, row as f64 * s], way));
        }
        (gains, losses)
    }
}
