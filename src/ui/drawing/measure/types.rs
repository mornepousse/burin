//! The small types of the measure tool.

use crate::geom::P;

/// What the measure tool is doing.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub(crate) enum MeasureMode {
    /// The distance between two points.
    #[default]
    Points,
    /// A piece of a shape (line, arc or curve) and the whole outline it belongs to.
    Shape,
    /// The model's height along a line, drawn as a new shape.
    Section,
}

/// The shape clicked with the measure tool: which outline of which shape, and where.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Inspected {
    pub vector: u64,
    pub path: usize,
    pub edge: usize,
}

/// The measure tool: what it measures and what it has been given.
#[derive(Default)]
pub(crate) struct MeasureState {
    pub line: Option<(P, P)>,
    /// What the measure tool measures, where the pointer is, and the shape clicked (`measure.rs`).
    pub mode: crate::ui::drawing::measure::MeasureMode,
    pub cursor: Option<P>,
    pub inspected: Option<crate::ui::drawing::measure::Inspected>,
    /// The first point is placed and the second not yet: the line follows the pointer.
    pub pending: bool,
    /// Where the first point's click was on the screen, to tell a drag from a click.
    pub press: Option<egui::Pos2>,
}
