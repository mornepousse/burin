//! The small choices of reading tools: what a column holds, and why a tool was left out.

/// What a column of a table, or a key of a tool library, holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Field {
    Name,
    Kind,
    Diameter,
    /// The flat at the tip of an engraving tool.
    TipDiameter,
    /// The angle between the two sides of a V.
    Angle,
    /// The angle of one side from the axis: half the V's.
    HalfAngle,
    Flutes,
    FluteLength,
    CornerRadius,
    Stepdown,
    Stepover,
    Feed,
    Plunge,
    Spindle,
    Number,
    Units,
    Notes,
    /// Known, and not wanted: a longer name than a wanted one it starts with ("feed per tooth").
    Ignored,
}

/// Why a tool of a file didn't become a row of the tool list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LeftOutTool {
    /// The same cutter (kind, diameter and angle) is in the list already, or earlier in the file.
    AlreadyThere,
    NoDiameter,
    /// A V-bit or an engraving tool without its angle.
    NoAngle,
    /// A kind of tool Burin doesn't cut with: thread mills, holders, probes…
    UnknownKind,
}
