//! The settings of a nesting run.

/// How a nesting run lays the parts out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// The gap kept free along the sheet's sides, or along the outline nested in.
    pub border: f64,
    /// The gap kept between two parts.
    pub clear: f64,
    /// The corner nesting starts in: a right one, a top one.
    pub from_right: bool,
    pub from_top: bool,
    /// The rows run along X, not up the sheet.
    pub along_x: bool,
    /// The angle parts may turn by, in degrees; 0 when they may not turn.
    pub turn_step: f64,
    /// By shape, a part may be mirrored.
    pub mirror: bool,
    /// Smaller parts may go into the holes of bigger ones.
    pub part_in_part: bool,
    /// How far apart the places tried are, in a hole or in an outline.
    pub resolution: f64,
}
