//! The small types of the series.

/// What a shape a maker puts on the sheet is for, which says the layer it goes on. Lengths in the job's unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum ShapeKind {
    /// A piece's outline, with the cuts through it that a profile follows.
    Outline,
    /// A hole to drill, of this diameter.
    Hole(f64),
    /// An outline to pocket, this deep.
    Pocket(f64),
    /// A line to engrave.
    Engraving,
    /// A line a 90° V-bit follows a board deep, to cut two edges at 45°.
    Mitre,
    /// A piece's name written on it.
    Label,
}
