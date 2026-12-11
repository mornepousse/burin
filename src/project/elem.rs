//! A part of a shape that can be pointed at: a point, a centre, a line or a round.

use crate::geometry::geom::{self, P};
use crate::project::constraints::round_shape;
use crate::project::Doc;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Elem {
    Node { v: u64, path: usize, node: usize },
    Centre { v: u64 },
    Seg { v: u64, path: usize, seg: usize },
    Round { v: u64 },
}

impl Elem {
    /// The same element of another shape (a copy of this one's).
    pub(crate) fn on_vector(self, to: u64) -> Elem {
        match self {
            Elem::Node { path, node, .. } => Elem::Node { v: to, path, node },
            Elem::Centre { .. } => Elem::Centre { v: to },
            Elem::Seg { path, seg, .. } => Elem::Seg { v: to, path, seg },
            Elem::Round { .. } => Elem::Round { v: to },
        }
    }

    /// The shape it is part of.
    pub fn vector(self) -> u64 {
        match self {
            Elem::Node { v, .. } | Elem::Centre { v } | Elem::Seg { v, .. } | Elem::Round { v } => v,
        }
    }

    /// Where it is on the drawing: a point, a centre, or the middle of a line.
    pub fn point_in(self, doc: &Doc) -> Option<P> {
        let v = doc.vectors.iter().find(|v| v.id == self.vector())?;
        match self {
            Elem::Node { path, node, .. } => v.paths.get(path)?.pts.get(node).copied(),
            Elem::Centre { .. } | Elem::Round { .. } => {
                if let Some((c, _)) = round_shape(v) {
                    return Some(c);
                }
                let (lo, hi) = geom::bbox(&v.paths)?;
                Some([(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0])
            }
            Elem::Seg { path, seg, .. } => {
                let (a, b) = v.paths.get(path)?.segments().nth(seg)?;
                Some([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0])
            }
        }
    }

    /// The two ends of the line it is.
    pub fn line_in(self, doc: &Doc) -> Option<(P, P)> {
        let Elem::Seg { v, path, seg } = self else { return None };
        doc.vectors.iter().find(|x| x.id == v)?.paths.get(path)?.segments().nth(seg)
    }
}
