//! A part of a shape that can be pointed at: a point, a centre, a line or a round.

use crate::constraints::round_shape;
use crate::Doc;
use burin_geometry::geom::{self, P};
use serde::{Deserialize, Serialize};

/// The shape number the sheet's corners and sides stand under: no shape has it.
pub const SHEET: u64 = 0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Elem {
    Node {
        v: u64,
        path: usize,
        node: usize,
    },
    Centre {
        v: u64,
    },
    Seg {
        v: u64,
        path: usize,
        seg: usize,
    },
    Round {
        v: u64,
    },
    /// A corner of the sheet, as a point that never moves: 0 bottom left, then round anticlockwise.
    SheetCorner {
        corner: usize,
    },
    /// A side of the sheet, as a line that never moves: 0 bottom, 1 right, 2 top, 3 left.
    SheetEdge {
        side: usize,
    },
}

/// The sheet's corners, bottom left first, going round anticlockwise.
pub fn sheet_corners(doc: &Doc) -> [P; 4] {
    let (w, h) = (doc.job.width(), doc.job.height());
    [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]]
}

impl Elem {
    /// The same element of another shape (a copy of this one's).
    pub(crate) fn on_vector(self, to: u64) -> Elem {
        match self {
            Elem::Node { path, node, .. } => Elem::Node { v: to, path, node },
            Elem::Centre { .. } => Elem::Centre { v: to },
            Elem::Seg { path, seg, .. } => Elem::Seg { v: to, path, seg },
            Elem::Round { .. } => Elem::Round { v: to },
            sheet @ (Elem::SheetCorner { .. } | Elem::SheetEdge { .. }) => sheet,
        }
    }

    /// The shape it is part of.
    pub fn vector(self) -> u64 {
        match self {
            Elem::Node { v, .. } | Elem::Centre { v } | Elem::Seg { v, .. } | Elem::Round { v } => v,
            Elem::SheetCorner { .. } | Elem::SheetEdge { .. } => SHEET,
        }
    }

    /// Whether it is part of the sheet rather than of a shape.
    pub fn on_sheet(self) -> bool {
        matches!(self, Elem::SheetCorner { .. } | Elem::SheetEdge { .. })
    }

    /// Where it is on the drawing: a point, a centre, or the middle of a line.
    pub fn point_in(self, doc: &Doc) -> Option<P> {
        match self {
            Elem::SheetCorner { corner } => return sheet_corners(doc).get(corner).copied(),
            Elem::SheetEdge { .. } => {
                let (a, b) = self.line_in(doc)?;
                return Some([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]);
            }
            _ => {}
        }
        let v = doc.vectors.iter().find(|v| v.id() == self.vector())?;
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
            Elem::SheetCorner { .. } | Elem::SheetEdge { .. } => None,
        }
    }

    /// The two ends of the line it is.
    pub fn line_in(self, doc: &Doc) -> Option<(P, P)> {
        if let Elem::SheetEdge { side } = self {
            let c = sheet_corners(doc);
            return (side < 4).then(|| (c[side], c[(side + 1) % 4]));
        }
        let Elem::Seg { v, path, seg } = self else { return None };
        doc.vectors.iter().find(|x| x.id() == v)?.paths.get(path)?.segments().nth(seg)
    }
}
