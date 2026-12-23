//! What the mouse is dragging in the 2D view.

use crate::geom::{Path, P};
use crate::project::{Elem, Prim, Vector};
use crate::ui::drawing::dimhandle::Pull;
use egui::{Pos2, Vec2};

#[derive(Clone, Debug, Default)]
pub enum Drag {
    #[default]
    None,
    Box(Pos2),
    Move {
        last: P,
        start: P,
    },
    /// `corner` by which handle it is (corners are types 6 to 9).
    /// `out`: how far the handle is drawn from its own place, taken off the pointer while dragging.
    Scale {
        anchor: P,
        middle: P,
        start: P,
        corner: bool,
        out: Vec2,
        /// How far the box it's a handle of is turned: the three places are as if it wasn't.
        angle: f64,
        orig: Vec<Vector>,
    },
    Rotate {
        centre: P,
        start: P,
        orig: Vec<Vector>,
    },
    RotateCentre,
    /// `start`: where the point was when the drag began, for values typed during it.
    Node {
        id: u64,
        path: usize,
        index: usize,
        start: P,
        /// The other points of the shape it is lined up with, across and up, while Shift is held.
        lined_up: [Option<P>; 2],
    },
    /// An anchor (`part` 0) or one of its handles (1 back, 2 on) of a curve being dragged.
    Handle {
        id: u64,
        anchor: usize,
        part: u8,
        /// The other anchors of the curve it is lined up with, across and up, while Shift is held.
        lined_up: [Option<P>; 2],
    },
    Draw {
        start: P,
    },
    /// A rectangle's corner being rounded: `radius` it had at `start`; `changed` once it has moved.
    Corner {
        id: u64,
        corner: usize,
        start: P,
        radius: f64,
        changed: bool,
    },
    /// A handle of a dimension.
    Dimension(Box<Pull>),
    /// A text slid along its curve.
    CurveText(u64),
    Measure {
        start: P,
    },
    Zoom(Pos2),
    /// A dimension's text, or a relation's badge, being moved aside.
    DimLabel {
        index: usize,
        last: Pos2,
        start: Pos2,
    },
    Envelope(usize),
    Guide(usize),
    Sketch {
        elem: Elem,
        last: P,
    },
    /// A tab of the toolpath form being slid along its shape.
    Tab(usize),
    /// A stretch of line dragged whole with the node tool, from `start`; `from` is the shape as it was.
    Stretch {
        stretch: crate::project::shapes::points::Stretch,
        start: P,
        from: Box<(Prim, Vec<Path>)>,
    },
    /// A box drawn with the node tool to pick the curve points inside it.
    NodeBox(Pos2),
}
