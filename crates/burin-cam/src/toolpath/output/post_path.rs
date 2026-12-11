//! One toolpath as a machine file takes it.

use super::*;

/// One cutting path ready for output.
#[derive(Clone, Copy)]
pub struct PostPath<'a> {
    pub name: &'a str,
    pub tool: &'a Tool,
    pub moves: &'a [Move],
    /// Seconds to pause at the bottom of each drill pass.
    pub dwell: f64,
    /// The same path with its exact arcs, when another program's file gave them.
    pub steps: Option<&'a [Step]>,
    /// The toolpath's own notes, for `[TOOLPATH_NOTES]`.
    pub notes: &'a str,
    /// Moves near a tight corner to cut more slowly, and the share of the cutting rate they get.
    pub slow: Option<&'a SlowMoves>,
}
