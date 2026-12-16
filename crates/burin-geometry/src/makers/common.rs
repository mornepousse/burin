//! What holds for every model: the board, the cutter and the play of the joints.

use crate::boxes::edge::relief_radius;

/// What holds for every model: the board's thickness, the cutter's diameter and the play left in
/// joints, in mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Common {
    thickness: f64,
    cutter: f64,
    play: f64,
}

impl Common {
    pub fn new(thickness: f64, cutter: f64, play: f64) -> Common {
        Common { thickness, cutter, play }
    }

    pub fn thickness(&self) -> f64 {
        self.thickness
    }

    pub fn cutter(&self) -> f64 {
        self.cutter
    }

    pub fn play(&self) -> f64 {
        self.play
    }

    /// The radius of the relief cut at an inside corner for this cutter.
    pub fn relief(&self) -> f64 {
        relief_radius(self.cutter)
    }
}
