//! A board standing out of the back board, seen from its side: its outline, with a tab on the edge
//! against the wall that goes through a slot in the back.

use crate::boxes::outline::finished;
use crate::geom::P;
use crate::makers::storage::slot::slot;
use crate::makers::{Common, Piece};

/// A board standing on its edge. Its body is drawn as seen from the side: along the distance from the wall
/// and the height, anticlockwise, from the bottom of the edge against the wall to the top of it. The tab
/// is that whole edge, a board thick, put through the back.
pub(super) struct Rib {
    name: &'static str,
    body: Vec<P>,
}

impl Rib {
    pub(super) fn new(name: &'static str, body: Vec<P>) -> Rib {
        Rib { name, body }
    }

    /// The height of the edge against the wall.
    pub(super) fn back_height(&self) -> f64 {
        let (first, last) = (self.body.first(), self.body.last());
        match (first, last) {
            (Some(bottom), Some(top)) => top[1] - bottom[1],
            _ => 0.0,
        }
    }

    /// The height of the whole body.
    pub(super) fn height(&self) -> f64 {
        let low = self.body.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
        let high = self.body.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
        high - low
    }

    /// The body with its tab, as the outline of the piece, started at the origin.
    fn points(&self, common: &Common) -> Vec<P> {
        let t = common.thickness();
        let (bottom, top) = (self.body.first().map_or(0.0, |p| p[1]), self.body.last().map_or(0.0, |p| p[1]));
        let mut points = self.body.clone();
        points.push([-t, top]);
        points.push([-t, bottom]);
        let low = points.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
        points.iter().map(|p| [p[0] + t, p[1] - low]).collect()
    }

    /// The piece, its inside corners cleared for the cutter.
    pub(super) fn piece(&self, common: &Common) -> Piece {
        Piece::new(self.name, finished(&self.points(common), common.relief()))
    }

    /// Where a point of the body, as drawn from the wall, is on the piece.
    pub(super) fn on_piece(&self, point: P, common: &Common) -> P {
        let t = common.thickness();
        let low = self.body.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
        [point[0] + t, point[1] - low]
    }

    /// The slot in the back for the tab, `at` along the back, the foot of the edge against the wall at
    /// `base` up the back: a board wide and as tall as the edge, with the play.
    pub(super) fn slot_in_back(&self, at: f64, base: f64, common: &Common) -> Vec<P> {
        let size = [common.thickness() + common.play(), self.back_height() + common.play()];
        slot([at, base + self.back_height() / 2.0], size, common.relief())
    }
}
