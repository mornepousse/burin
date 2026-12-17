//! A tray of compartments side by side, its front lower than its back: the pieces of the slanted tray,
//! the stepped one and the card holder, which differ in how the top of the sides goes and in the front.

use super::frame::Frame;
use super::layout::{compartment, dividers_at};
use super::partition::Partition;
use super::slot::{slots_along, with_cuts};
use super::walls::{HandleWalls, Walls};
use crate::geom::P;
use crate::makers::{Common, MakerProblem, Piece};

/// The part of a divider's height, from its bottom, where its tabs begin and end.
const TAB_SPAN: [f64; 2] = [0.25, 0.75];

/// What a row of compartments is: how many, how wide each is inside, and the outside depth, back height
/// and front height; with stairs in the top of its sides, or a slope, and a wall at its front or none.
#[derive(Clone, Copy, Debug)]
pub(in crate::makers) struct RowTray {
    compartments: usize,
    each: f64,
    depth: f64,
    height: f64,
    front_height: f64,
    stairs: usize,
    open_front: bool,
}

impl RowTray {
    pub(in crate::makers) fn new(compartments: usize, each: f64, depth: f64, height: f64, front_height: f64) -> RowTray {
        RowTray { compartments, each, depth, height, front_height, stairs: 0, open_front: false }
    }

    /// The same tray, its sides going down to the front in `stairs` stairs.
    pub(in crate::makers) fn in_stairs(self, stairs: usize) -> RowTray {
        RowTray { stairs, ..self }
    }

    /// The same tray with no wall at its front.
    pub(in crate::makers) fn open_front(self) -> RowTray {
        RowTray { open_front: true, ..self }
    }

    /// The width of the whole tray outside: its compartments, the dividers between them and the walls.
    pub(in crate::makers) fn width(&self, t: f64) -> f64 {
        self.compartments as f64 * self.each + (self.compartments + 1) as f64 * t
    }

    /// The floor, the walls and one divider for each line between two compartments.
    pub(in crate::makers) fn pieces(&self, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
        let t = common.thickness();
        let w = self.width(t);
        let mut frame = Frame::flat([w, self.depth, self.height]).lowered(self.front_height).in_stairs(self.stairs);
        if self.open_front {
            frame = frame.open_front();
        }
        let walls = Walls::new(&frame, common)?.with_handles(HandleWalls::Back);
        let dividers = self.compartments - 1;
        if compartment(w, t, dividers) < common.cutter() {
            return Err(MakerProblem::NoRoom { what: "Too many compartments for the tray" });
        }
        let xs = dividers_at(w, t, dividers);
        let low = frame.lower_wall() - t;
        let tab = [low * TAB_SPAN[0], low * TAB_SPAN[1]];
        let mut walls = walls.on_ends(with_cuts(slots_along(&xs, [t + tab[0], t + tab[1]], common)));
        let top: Vec<P> = frame.top(t).iter().map(|p| [p[0], p[1] - t]).collect();
        let mut divider = Partition::new("Divider", self.depth, top).with_ears(tab, t);
        if self.open_front {
            let (from, to) = (self.depth / 2.0 - self.depth / 6.0, self.depth / 2.0 + self.depth / 6.0);
            divider = divider.with_open_front().with_foot(from, to, t);
            walls = walls.on_floor(with_cuts(slots_along(&xs, [from, to], common)));
        }
        let mut pieces = walls.into_pieces()?;
        if dividers > 0 {
            pieces.push(divider.piece(common).copies(dividers));
        }
        Ok(pieces)
    }
}
