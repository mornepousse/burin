//! The screws that hang a model on the wall: two holes through the board near its top corners, with
//! a pocket for each screw head when asked.

use crate::geom::{circle, inside_even_odd, Path, P};
use crate::makers::storage::holes::with_hole;
use crate::makers::{Common, MakerProblem, Piece, Setting, Values};
use std::f64::consts::TAU;

/// How far the centre of a hanging hole is from the top and from the side of the board, in mm.
pub(super) const INSET: f64 = 15.0;
/// The board left under what a model holds, in mm.
pub(super) const BOTTOM_MARGIN: f64 = 15.0;
/// The board left above what a model holds, for the hanging holes, in mm.
pub(super) const TOP_BAND: f64 = 30.0;
/// The narrowest board that can hang by two holes, between its edges, in mm.
const NARROWEST: f64 = 4.0 * INSET;
/// How deep a pocket for a screw head goes, as a share of the board.
const HEAD_DEPTH_SHARE: f64 = 0.5;
/// How many points round a hole are looked at to see what it meets.
const POINTS_ROUND: usize = 16;
/// How far a hanging hole keeps from a slot or an edge, in mm.
const KEEP_CLEAR: f64 = 1.0;

/// The hole for a hanging screw, a setting of every model on the wall.
pub(super) const HANG_HOLE: Setting = Setting::length("hang", "Hanging screw hole", 5.0, 0.1, 12.0);
/// Whether each screw head sinks into a pocket of its own.
pub(super) const HANG_SINK: Setting = Setting::check("sink", "Sink the screw heads", false);

/// The hanging holes asked for.
pub(super) struct Hanging {
    hole: f64,
    sink: bool,
}

impl Hanging {
    /// The holes the values ask for.
    pub(super) fn of(values: &Values) -> Hanging {
        Hanging { hole: values.get("hang"), sink: values.on("sink") }
    }

    /// The board with a hanging hole near each of its top corners, `edge` in from its sides and its
    /// top: a board `size` wide and tall. Refused when it is too narrow, or a hole would meet a slot
    /// or the edge of the outline.
    pub(super) fn on_back(&self, piece: Piece, size: [f64; 2], edge: f64, common: &Common) -> Result<Piece, MakerProblem> {
        if size[0] - 2.0 * edge < NARROWEST {
            return Err(MakerProblem::NoRoom { what: "The board is too narrow to hang" });
        }
        let y = size[1] - edge - INSET;
        let spots = [[edge + INSET, y], [size[0] - edge - INSET, y]];
        for spot in spots {
            if !self.is_clear(&piece, spot) {
                return Err(MakerProblem::NoRoom { what: "The hanging holes run into a slot or an edge" });
            }
        }
        let mut hung = piece;
        for spot in spots {
            if self.sink {
                hung = hung.with_pocket(circle(spot, self.hole), common.thickness() * HEAD_DEPTH_SHARE);
            }
            hung = with_hole(hung, spot, self.hole, common);
        }
        Ok(hung)
    }

    /// The piece with one through hole of the hanging screws' diameter at `spot`.
    pub(super) fn through(&self, piece: Piece, spot: P, common: &Common) -> Piece {
        with_hole(piece, spot, self.hole, common)
    }

    /// Whether a hole at `spot`, with its pocket, is wholly inside the outline and away from the cuts.
    fn is_clear(&self, piece: &Piece, spot: P) -> bool {
        let reach = if self.sink { self.hole } else { self.hole / 2.0 } + KEEP_CLEAR;
        let outline = Path::closed(piece.outline().to_vec());
        let cuts: Vec<Path> = piece.cuts().iter().map(|cut| Path::closed(cut.clone())).collect();
        let mut points = vec![spot];
        for k in 0..POINTS_ROUND {
            let angle = TAU * k as f64 / POINTS_ROUND as f64;
            points.push([spot[0] + reach * angle.cos(), spot[1] + reach * angle.sin()]);
        }
        let all_inside = points.iter().all(|p| inside_even_odd([&outline], *p));
        let none_in_a_cut = points.iter().all(|p| cuts.iter().all(|cut| !inside_even_odd([cut], *p)));
        all_inside && none_in_a_cut
    }
}
