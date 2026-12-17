//! A board standing out of the back board, seen from its side: its outline, with a tab on the edge
//! against the wall that goes through a slot in the back.

use crate::boxes::outline::finished;
use crate::geom::P;
use crate::makers::storage::slot::slot;
use crate::makers::{Common, Piece};

/// A board standing on its edge. Its body is drawn as seen from the side: along the distance from the wall
/// and the height, anticlockwise, from the bottom of the edge against the wall to the top of it. The tab
/// is that whole edge, a board thick, put through the back.
pub(in crate::makers) struct Rib {
    name: &'static str,
    body: Vec<P>,
    foot: Option<Foot>,
}

/// A foot behind the back board, at the bottom of the tab: how far it goes back from the back board's rear
/// face, and how far it hangs below the tab.
#[derive(Clone, Copy)]
struct Foot {
    depth: f64,
    drop: f64,
}

impl Rib {
    pub(in crate::makers) fn new(name: &'static str, body: Vec<P>) -> Rib {
        Rib { name, body, foot: None }
    }

    /// The same board with an L-shaped tab: a foot behind the back board, `depth` deep and hanging `drop` below the tab.
    /// Pushed through its slot and let down by `drop`, the foot is behind the wood under the slot and holds the board in.
    pub(in crate::makers) fn with_foot(self, depth: f64, drop: f64) -> Rib {
        Rib { foot: Some(Foot { depth, drop }), ..self }
    }

    /// How far the foot hangs below the tab, 0 without one.
    fn drop(&self) -> f64 {
        self.foot.map_or(0.0, |foot| foot.drop)
    }

    /// How far the foot goes back from the back board's rear face, 0 without one.
    fn foot_depth(&self) -> f64 {
        self.foot.map_or(0.0, |foot| foot.depth)
    }

    /// How tall the slot in the back is: the tab with the play, and room to let the foot down.
    pub(in crate::makers) fn slot_height(&self, common: &Common) -> f64 {
        self.back_height() + self.drop() + common.play()
    }

    /// The height of the edge against the wall.
    pub(in crate::makers) fn back_height(&self) -> f64 {
        let (first, last) = (self.body.first(), self.body.last());
        match (first, last) {
            (Some(bottom), Some(top)) => top[1] - bottom[1],
            _ => 0.0,
        }
    }

    /// The height of the whole body.
    pub(in crate::makers) fn height(&self) -> f64 {
        let low = self.body.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
        let high = self.body.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
        high - low
    }

    /// The body with its tab, as the outline of the piece, started at the origin.
    fn points(&self, common: &Common) -> Vec<P> {
        let t = common.thickness();
        let (bottom, top) = (self.body.first().map_or(0.0, |p| p[1]), self.body.last().map_or(0.0, |p| p[1]));
        let mut points = self.body.clone();
        match self.foot {
            None => points.extend([[-t, top], [-t, bottom]]),
            Some(Foot { depth, drop }) => {
                points.extend([[-t - depth, top], [-t - depth, bottom - drop], [-t, bottom - drop], [-t, bottom]])
            }
        }
        let low = points.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
        points.iter().map(|p| [p[0] + t + self.foot_depth(), p[1] - low]).collect()
    }

    /// The piece, its inside corners cleared for the cutter.
    pub(in crate::makers) fn piece(&self, common: &Common) -> Piece {
        Piece::new(self.name, finished(&self.points(common), common.relief()))
    }

    /// Where a point of the body, as drawn from the wall, is on the piece.
    pub(in crate::makers) fn on_piece(&self, point: P, common: &Common) -> P {
        let t = common.thickness();
        let low = self.body.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
        [point[0] + t + self.foot_depth(), point[1] - low]
    }

    /// The slot in the back for the tab, `at` along the back, the foot of the edge against the wall at
    /// `base` up the back: a board wide and as tall as the edge, with the play and the room for the foot.
    pub(in crate::makers) fn slot_in_back(&self, at: f64, base: f64, common: &Common) -> Vec<P> {
        let size = [common.thickness() + common.play(), self.slot_height(common)];
        slot([at, base + (self.back_height() + self.drop()) / 2.0], size, common.relief())
    }
}
