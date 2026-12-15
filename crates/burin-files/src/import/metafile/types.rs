//! The small values a metafile's drawing keeps: its pen and brush, what is saved of it, and what
//! its objects are.

use super::mapping::Mapping;
use crate::import::LeftOuts;
use burin_geometry::geom::Path;

/// The colours lines and fills are drawn in, as the file gives them (red in the lowest byte);
/// none when the pen or brush draws nothing.
#[derive(Clone, Copy, Debug)]
pub(super) struct Ink {
    pub(super) pen: Option<u32>,
    pub(super) brush: Option<u32>,
}

/// What the drawing has in force, saved and brought back as a whole.
#[derive(Clone, Debug)]
pub(super) struct State {
    pub(super) mapping: Mapping,
    pub(super) ink: Ink,
    /// Arcs go clockwise on the device, not the other way.
    pub(super) clockwise: bool,
}

/// An object the file makes and then chooses: a pen or a brush with its colour, or something else
/// (a font, a palette…) that only takes its place.
#[derive(Clone, Copy, Debug)]
pub(super) enum Object {
    Pen(Option<u32>),
    Brush(Option<u32>),
    Other,
}

/// What playing a file gave: its lines, each with its colour, what was left out, whether the file
/// said how big its drawing is, and how many records it holds in the newer form Burin doesn't
/// read, with whether they are its only drawing (rather than a copy of what the others draw).
#[derive(Debug, Default)]
pub(super) struct Played {
    pub(super) lines: Vec<(usize, Path)>,
    pub(super) left_out: LeftOuts,
    pub(super) sized: bool,
    pub(super) newer_records: usize,
    pub(super) newer_only: bool,
}
