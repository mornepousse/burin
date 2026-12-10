//! A part of a shape that can be pointed at: a point, a centre, a line or a round.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Elem {
    Node { v: u64, path: usize, node: usize },
    Centre { v: u64 },
    Seg { v: u64, path: usize, seg: usize },
    Round { v: u64 },
}

impl Elem {
    pub fn vector_id(self) -> u64 {
        self.vector()
    }

    /// The same element of another shape (a copy of this one's).
    pub fn on_vector(self, to: u64) -> Elem {
        match self {
            Elem::Node { path, node, .. } => Elem::Node { v: to, path, node },
            Elem::Centre { .. } => Elem::Centre { v: to },
            Elem::Seg { path, seg, .. } => Elem::Seg { v: to, path, seg },
            Elem::Round { .. } => Elem::Round { v: to },
        }
    }

    pub(super) fn vector(self) -> u64 {
        match self {
            Elem::Node { v, .. } | Elem::Centre { v } | Elem::Seg { v, .. } | Elem::Round { v } => v,
        }
    }
}
