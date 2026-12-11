//! `Want`: what the next click on the drawing should land on.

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
