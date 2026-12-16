//! An open-fronted cabinet: a floor, two sides and a back, with level shelves between, each held by tabs
//! through slots in the sides and the back. The shelves may have round scoops in their front edge.

use super::frame::Frame;
use super::shelves::Shelves;
use super::trimmed::without_circle;
use super::walls::Walls;
use crate::geom::P;
use crate::makers::{Common, MakerProblem, Piece};

/// A round scoop in the front edge of a shelf, for a jar to stand in: its centre, a little behind the
/// edge, and its radius, in the shelf's own measures.
#[derive(Clone, Copy, Debug)]
pub(super) struct Scoop {
    pub(super) centre: P,
    pub(super) radius: f64,
}

/// A cabinet: how wide and deep it is outside, how many compartments it has, how tall each is inside, and
/// the scoops in its shelves.
#[derive(Clone, Debug)]
pub(super) struct Cabinet {
    width: f64,
    depth: f64,
    compartments: usize,
    space: f64,
    scoops: Vec<Scoop>,
}

impl Cabinet {
    pub(super) fn new(width: f64, depth: f64, compartments: usize, space: f64) -> Cabinet {
        Cabinet { width, depth, compartments, space, scoops: Vec::new() }
    }

    /// The same cabinet with these scoops in the front edge of its shelves.
    pub(super) fn with_scoops(self, scoops: Vec<Scoop>) -> Cabinet {
        Cabinet { scoops, ..self }
    }

    /// How tall the cabinet is outside: the floor, each compartment, and a shelf between each two.
    pub(super) fn height(&self, t: f64) -> f64 {
        t + self.compartments as f64 * self.space + (self.compartments - 1) as f64 * t
    }

    /// The floor, the back and the side, and the shelves between the compartments.
    pub(super) fn pieces(&self, common: &Common) -> Result<Vec<Piece>, MakerProblem> {
        let t = common.thickness();
        let height = self.height(t);
        let levels: Vec<f64> = (1..self.compartments).map(|k| t + k as f64 * self.space + (k - 1) as f64 * t).collect();
        let rack = Shelves::new(self.width, self.depth, false);
        rack.fit(&levels, height, common)?;
        let frame = Frame::flat([self.width, self.depth, height]).open_front();
        let mut pieces = rack.slots(Walls::new(&frame, common)?, &levels, common).into_pieces()?;
        if !levels.is_empty() {
            let plate = rack.plate("Shelf", common);
            let outline = self.scoops.iter().fold(plate.outline().to_vec(), |outline, s| without_circle(&outline, s.centre, s.radius));
            pieces.push(Piece::new(plate.name(), outline).copies(levels.len()));
        }
        Ok(pieces)
    }
}
