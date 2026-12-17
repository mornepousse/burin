//! The floor and walls of a tray, jointed with fingers, ready to take slots and grooves.

use super::frame::Frame;
use super::trimmed::below;
use crate::boxes::edge::{Edge, EdgeSide};
use crate::boxes::BoxSpec;
use crate::makers::handles::handled;
use crate::makers::joints::{board_fits, fingered, gaps_fit, jointed, jointed_trimmed};
use crate::makers::stackable::walled;
use crate::makers::{Common, MakerProblem, Piece};

/// How wide a finger is, in boards: as near as the number of fingers lets it be.
const FINGER_BOARDS: f64 = 3.0;

/// The walls of a tray a handle goes on, when the model declares them and the assembly has a handle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::makers) enum HandleWalls {
    /// The front, when there is one, and the back.
    Ends,
    /// The back only: the front is low, or open.
    Back,
}

/// The floor, the walls, and the two sides of a tray, which are alike.
pub(in crate::makers) struct Walls {
    floor: Piece,
    front: Option<Piece>,
    back: Piece,
    side: Piece,
    handles: Option<HandleWalls>,
    common: Common,
}

impl Walls {
    /// The pieces of a tray of this frame: a floor under the four walls, or three when the front is open.
    /// The front and the back keep the ends of their edges, the floor those of its sides'.
    pub(in crate::makers) fn new(frame: &Frame, common: &Common) -> Result<Walls, MakerProblem> {
        let [w, d, h] = frame.size();
        let low = frame.front_height();
        let t = common.thickness();
        let lengths = [w, d, h];
        board_fits(&lengths, common)?;
        if frame.has_front_wall() {
            board_fits(&[low], common)?;
        }
        let (x, y, z) = (fingers(w, common)?, fingers(d, common)?, fingers(h, common)?);
        let zf = if frame.has_front_wall() { fingers(low, common)? } else { z };
        let jointed_edges = if frame.has_front_wall() { vec![x, y, z, zf] } else { vec![x, y, z] };
        gaps_fit(&jointed_edges, common)?;
        let open = |length: f64| Edge::plain(length, t);
        let (keeps, gives) = (EdgeSide::Keeps, EdgeSide::Gives);
        let wall = frame.has_front_wall();
        let floor = [if wall { x.side(gives) } else { open(w) }, y.side(keeps), x.side(gives), y.side(keeps)];
        let back = [x.side(keeps), z.side(keeps), open(w), z.side(keeps)];
        let front = [x.side(keeps), zf.side(keeps), open(w), zf.side(keeps)];
        let front_edge = if wall { zf.side(gives).extended(h - low, 0.0) } else { open(h) };
        let side = [y.side(gives), z.side(gives), open(d), front_edge];
        let top = frame.top(t);
        // A slanted or stepped side has no level top for a recess: only the level walls take feet.
        let side_piece = if frame.is_level() {
            walled("Side", &side, common)?
        } else {
            jointed_trimmed("Side", &side, common, |outline| below(outline, &top))
        };
        Ok(Walls {
            floor: jointed("Floor", &floor, common),
            front: if wall { Some(walled("Front", &front, common)?) } else { None },
            back: walled("Back", &back, common)?,
            side: side_piece,
            handles: None,
            common: *common,
        })
    }

    /// The same walls, declared to take the assembly's handle on these walls.
    pub(in crate::makers) fn with_handles(self, on: HandleWalls) -> Walls {
        Walls { handles: Some(on), ..self }
    }

    /// The floor changed by `change`.
    pub(in crate::makers) fn on_floor(self, change: impl Fn(Piece) -> Piece) -> Walls {
        Walls { floor: change(self.floor), ..self }
    }

    /// The front and the back, when there is a front, each changed by `change`.
    pub(in crate::makers) fn on_ends(self, change: impl Fn(Piece) -> Piece) -> Walls {
        Walls { front: self.front.map(&change), back: change(self.back), ..self }
    }

    /// The side changed by `change`.
    pub(in crate::makers) fn on_side(self, change: impl Fn(Piece) -> Piece) -> Walls {
        Walls { side: change(self.side), ..self }
    }

    /// The pieces to make: the floor, the front if there is one, the back, and the side twice. The walls
    /// declared for handles take them last, once their slots are cut; refused when a handle doesn't fit.
    pub(in crate::makers) fn into_pieces(self) -> Result<Vec<Piece>, MakerProblem> {
        let (mut front, mut back) = (self.front, self.back);
        match self.handles {
            Some(HandleWalls::Ends) => {
                front = front.map(|piece| handled(piece, &self.common)).transpose()?;
                back = handled(back, &self.common)?;
            }
            Some(HandleWalls::Back) => back = handled(back, &self.common)?,
            None => {}
        }
        let mut pieces = vec![self.floor];
        pieces.extend(front);
        pieces.extend([back, self.side.copies(2)]);
        Ok(pieces)
    }
}

/// An edge `length` long with fingers about three boards wide.
fn fingers(length: f64, common: &Common) -> Result<Edge, MakerProblem> {
    let t = common.thickness();
    fingered(length, common, BoxSpec::fingers_near(length, t, FINGER_BOARDS * t))
}
