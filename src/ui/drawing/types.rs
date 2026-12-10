//! The words the drawing's files share: small types that several of them, or other folders, use.

use crate::geom::P;

pub(crate) use super::class::Class;
pub(crate) use super::drag::Drag;
pub(crate) use super::elem::Elem;
pub(crate) use super::guide::Guide;
pub(crate) use super::nest_where::Where;

/// Which way a dimension between two points is measured.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DimMode {
    Smart,
    Horizontal,
    Vertical,
}

/// What a click may land on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Want {
    Point,
    Line,
    Circle,
    LineOrCircle,
    PointOrLine,
    Any,
}

/// The sheet nesting lays the parts out on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum OnSheet {
    /// The one showing.
    #[default]
    Shown,
    Number(usize),
    New,
}

/// A problem found by the vector validator, with where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IssueKind {
    ZeroLength,
    Overlap,
    Intersection,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Issue {
    pub kind: IssueKind,
    pub at: P,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DimKind {
    Length,
    Vertical,
    Horizontal,
}

/// Which way an edge alignment goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

/// How the envelope around the shapes is defined.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EnvelopeKind {
    BoundingBox,
    OneCurve,
    TwoCurves,
}
