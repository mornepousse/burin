//! What a click on the drawing asks for: `Want`, what it should land on, and `DimMode`, which way a
//! dimension is measured.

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

/// Which way a dimension between two points is measured.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DimMode {
    Smart,
    Horizontal,
    Vertical,
}
