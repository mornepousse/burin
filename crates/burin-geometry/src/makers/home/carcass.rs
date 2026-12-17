//! The five or six boards of a box jointed with fingers: a floor, two walls across, two sides, and a top
//! or none. The edges are made once, so every piece that meets another has the same fingers.

use crate::boxes::edge::{Edge, EdgeSide};
use crate::boxes::BoxSpec;
use crate::makers::joints::{board_fits, fingered, gaps_fit};
use crate::makers::{Common, MakerProblem};

/// How wide a finger is, in boards: as near as the number of fingers lets it be.
const FINGER_BOARDS: f64 = 3.0;

/// The fingers along the width, the depth and the height of a box.
#[derive(Debug, Clone, Copy)]
pub(in crate::makers) struct Carcass {
    x: Edge,
    y: Edge,
    z: Edge,
    thickness: f64,
    open_top: bool,
}

impl Carcass {
    /// The edges of a box `size` wide, deep and high outside, with no top when `open_top`. Refused when a
    /// length is too short for the board, or a finger or a gap is too narrow for the cutter.
    pub(in crate::makers) fn new(size: [f64; 3], open_top: bool, common: &Common) -> Result<Carcass, MakerProblem> {
        board_fits(&size, common)?;
        let x = fingers(size[0], common)?;
        let y = fingers(size[1], common)?;
        let z = fingers(size[2], common)?;
        gaps_fit(&[x, y, z], common)?;
        Ok(Carcass { x, y, z, thickness: common.thickness(), open_top })
    }

    /// The edges of the floor, and of the top when there is one: bottom, right, top, left.
    pub(in crate::makers) fn floor(&self) -> [Edge; 4] {
        let (gives, keeps) = (EdgeSide::Gives, EdgeSide::Keeps);
        [self.x.side(gives), self.y.side(keeps), self.x.side(gives), self.y.side(keeps)]
    }

    /// The edges of the two walls across the width: the floor's x edge, the corners' z edges.
    pub(in crate::makers) fn wall(&self) -> [Edge; 4] {
        let keeps = EdgeSide::Keeps;
        let top = if self.open_top { Edge::plain(self.x.length(), self.thickness) } else { self.x.side(keeps) };
        [self.x.side(keeps), self.z.side(keeps), top, self.z.side(keeps)]
    }

    /// The edges of the two sides, which go between the walls.
    pub(in crate::makers) fn side(&self) -> [Edge; 4] {
        let gives = EdgeSide::Gives;
        let top = if self.open_top { Edge::plain(self.y.length(), self.thickness) } else { self.y.side(gives) };
        [self.y.side(gives), self.z.side(gives), top, self.z.side(gives)]
    }
}

/// An edge `length` long with fingers about three boards wide.
pub(in crate::makers) fn fingers(length: f64, common: &Common) -> Result<Edge, MakerProblem> {
    let t = common.thickness();
    fingered(length, common, BoxSpec::fingers_near(length, t, FINGER_BOARDS * t))
}
