//! The small types of ordering: what is known of a shape, and the ways of sweeping.

use super::*;

/// What the way of ordering needs to know about a shape.
#[derive(Clone, Copy)]
pub(in crate::cam::toolpath) struct Placed {
    pub(in crate::cam::toolpath) start: P,
    pub(in crate::cam::toolpath) end: P,
    pub(in crate::cam::toolpath) lo: P,
    pub(in crate::cam::toolpath) hi: P,
}

/// The three ways that sweep over cells of shapes.
#[derive(Clone, Copy, PartialEq)]
pub(in crate::cam::toolpath) enum Sweep {
    /// Column by column.
    LeftToRight,
    /// Row by row.
    BottomToTop,
    /// Always on to the nearest cell with something in it.
    Grid,
}
