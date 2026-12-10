//! The moves of a toolpath as they are made: cutting, lifting, travelling, coming down.

use super::*;

pub(super) struct Emit<'a> {
    pub(super) moves: Vec<Move>,
    pub(super) m: Machine,
    /// Added to the cutting height when the path follows the 3D model.
    pub(super) project: Option<&'a Grid>,
    pub(super) top: f64,
    /// Closer than this counts as the same spot.
    pub(super) same_spot: f64,
}

impl Emit<'_> {
    pub(super) fn z_at(&self, x: f64, y: f64, z: f64) -> f64 {
        match self.project {
            Some(g) => z + g.sample(x, y) as f64 - self.top,
            None => z,
        }
    }
    pub(super) fn last(&self) -> [f64; 3] {
        self.moves.last().map_or(self.m.home(), |m| m.p)
    }
    pub(super) fn rapid(&mut self, p: [f64; 3]) {
        self.moves.push(Move { p, rapid: true, join: false });
    }
    pub(super) fn feed(&mut self, x: f64, y: f64, z: f64) {
        let z = self.z_at(x, y, z);
        self.moves.push(Move { p: [x, y, z], rapid: false, join: false });
    }
    /// From one cut to the next at cutting speed without lifting: a join.
    pub(super) fn join(&mut self, x: f64, y: f64, z: f64) {
        self.feed(x, y, z);
        if let Some(m) = self.moves.last_mut() {
            m.join = true;
        }
    }
    pub(super) fn retract(&mut self) {
        let l = self.last();
        if l[2] < self.m.safe_z() {
            self.rapid([l[0], l[1], self.m.safe_z()]);
        }
    }
    /// Lifts, travels, and comes down to the start of a cut.
    pub(super) fn go_to(&mut self, x: f64, y: f64, z: f64) {
        // Already in the material right there: straight on down, with no need to lift.
        let l = self.last();
        if l[2] < self.m.safe_z() && (l[0] - x).hypot(l[1] - y) < self.same_spot {
            if (l[2] - z).abs() > self.same_spot {
                self.feed(x, y, z);
            }
            return;
        }
        self.retract();
        let safe = self.m.safe_z();
        self.rapid([x, y, safe]);
        let near = self.z_at(x, y, 0.0) + self.m.plunge_gap();
        if near < safe && near > self.z_at(x, y, z) {
            self.rapid([x, y, near]);
        }
        self.feed(x, y, z);
    }
}
