//! An anchor point of a curve, with its two handles, and the kinds of point it can be.

use crate::geometry::geom::P;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Anchor {
    pub at: P,
    /// The handle towards the previous anchor (equal to `at` when there is none).
    pub back: P,
    /// The handle towards the next anchor.
    pub on: P,
    pub smooth: bool,
    /// Its handles are worked out from its neighbours, and follow them when they move.
    #[serde(default)]
    pub smart: bool,
}

impl Anchor {
    pub fn corner(at: P) -> Self {
        Anchor { at, back: at, on: at, smooth: false, smart: false }
    }

    pub fn moved(mut self, f: &impl Fn(P) -> P) -> Self {
        self.at = f(self.at);
        self.back = f(self.back);
        self.on = f(self.on);
        self
    }

    pub fn kind(&self) -> Kind {
        if self.smart {
            Kind::Smart
        } else if self.smooth {
            Kind::Smooth
        } else {
            Kind::Sharp
        }
    }
}

/// What kind of point an anchor is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A corner: the line may turn there.
    Sharp,
    /// The line goes straight through: its two handles stay in line.
    Smooth,
    /// Smooth, its handles set by themselves from the points beside it.
    Smart,
}
