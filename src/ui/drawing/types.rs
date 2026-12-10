//! The words the drawing's files share: small types that several of them, or other folders, use.

use crate::cam::toolpath;
use crate::geom::{Path, P};
use crate::ui::doc::Prim;
use egui::{Pos2, Rect, Vec2};
use serde::{Deserialize, Serialize};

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
        orig: Vec<(u64, Vec<Path>)>,
    },
    Rotate {
        centre: P,
        start: P,
        /// How far it has been turned yet, in degrees.
        so_far: f64,
        orig: Vec<(u64, Vec<Path>)>,
    },
    RotateCentre,
    /// `start`: where the point was when the drag began, for values typed during it.
    Node {
        id: u64,
        path: usize,
        index: usize,
        start: P,
    },
    /// An anchor (`part` 0) or one of its handles (1 back, 2 on) of a curve being dragged.
    Handle {
        id: u64,
        anchor: usize,
        part: u8,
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
    Dimension(Box<crate::ui::drawing::dimhandle::Pull>),
    /// A text slid along its curve.
    CurveText(u64),
    Measure {
        start: P,
    },
    Zoom(Pos2),
    DimLabel {
        index: usize,
        last: Pos2,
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
        stretch: crate::ui::drawing::nodes::Stretch,
        start: P,
        from: Box<(Prim, Vec<Path>)>,
    },
    /// A box drawn with the node tool to pick the curve points inside it.
    NodeBox(Pos2),
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Elem {
    Node { v: u64, path: usize, node: usize },
    Centre { v: u64 },
    Seg { v: u64, path: usize, seg: usize },
    Round { v: u64 },
}

impl Elem {
    pub fn vector_id(self) -> u64 {
        self.vector()
    }

    /// The same element of another shape (a copy of this one's).
    pub fn on_vector(self, to: u64) -> Elem {
        match self {
            Elem::Node { path, node, .. } => Elem::Node { v: to, path, node },
            Elem::Centre { .. } => Elem::Centre { v: to },
            Elem::Seg { path, seg, .. } => Elem::Seg { v: to, path, seg },
            Elem::Round { .. } => Elem::Round { v: to },
        }
    }

    pub(super) fn vector(self) -> u64 {
        match self {
            Elem::Node { v, .. } | Elem::Centre { v } | Elem::Seg { v, .. } | Elem::Round { v } => v,
        }
    }
}

/// Which way a dimension between two points is measured.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DimMode {
    Smart,
    Horizontal,
    Vertical,
}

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

/// The sheet nesting lays the parts out on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum OnSheet {
    /// The one showing.
    #[default]
    Shown,
    Number(usize),
    New,
}

/// Where nesting lays the parts out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Where {
    pub sheet: OnSheet,
    /// Keeps clear of the shapes that are on the sheet already.
    pub around: bool,
    /// The 3D shapes a part holds, and what's drawn on the other face of it, go along with it.
    pub along: bool,
}

impl Default for Where {
    fn default() -> Self {
        Where { sheet: OnSheet::Shown, around: false, along: true }
    }
}

/// A straight line across the job to draw against: up and down (`vertical`, at an X) or across
/// (at a Y), or turned by `turn` degrees about a point on it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Guide {
    pub vertical: bool,
    pub at: f64,
    /// Where along it the guide turns about (a Y for an upright guide, an X for one across).
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub pivot: f64,
    /// Degrees it is turned from upright, or from across, anticlockwise.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub turn: f64,
    /// A locked guide stays where it is: it can't be dragged.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
}

impl Guide {
    pub fn straight(vertical: bool, at: f64) -> Self {
        Guide { vertical, at, pivot: 0.0, turn: 0.0, locked: false }
    }

    /// A point it goes through.
    pub fn point(&self) -> P {
        if self.vertical {
            [self.at, self.pivot]
        } else {
            [self.pivot, self.at]
        }
    }

    /// Its direction, in degrees from the X axis.
    pub fn angle(&self) -> f64 {
        (if self.vertical { 90.0 } else { 0.0 }) + self.turn
    }

    /// Whether it runs straight up or straight across.
    pub fn is_straight(&self) -> bool {
        self.turn.abs() < crate::geom::SAME
    }

    pub(super) fn dir(&self) -> P {
        let a = self.angle().to_radians();
        [a.cos(), a.sin()]
    }

    /// How far `p` is from it.
    pub fn distance(&self, p: P) -> f64 {
        let (o, d) = (self.point(), self.dir());
        ((p[0] - o[0]) * d[1] - (p[1] - o[1]) * d[0]).abs()
    }

    /// The point on it nearest `p`.
    pub fn nearest(&self, p: P) -> P {
        let (o, d) = (self.point(), self.dir());
        let t = (p[0] - o[0]) * d[0] + (p[1] - o[1]) * d[1];
        [o[0] + d[0] * t, o[1] + d[1] * t]
    }

    /// Moves it so it goes through `p`, keeping its angle.
    pub fn through(&mut self, p: P) {
        if self.vertical {
            (self.at, self.pivot) = (p[0], if self.is_straight() { self.pivot } else { p[1] });
        } else {
            (self.at, self.pivot) = (p[1], if self.is_straight() { self.pivot } else { p[0] });
        }
    }

    /// Turns it to `degrees` from the X axis about the point it goes through. Upright and across
    /// become plain upright and across guides again.
    pub fn set_angle(&mut self, degrees: f64) {
        let p = self.point();
        let a = degrees.rem_euclid(180.0);
        if (a - 90.0).abs() < crate::geom::SAME {
            *self = Guide { vertical: true, at: p[0], pivot: p[1], turn: 0.0, locked: self.locked };
        } else if a < crate::geom::SAME || (a - 180.0).abs() < crate::geom::SAME {
            *self = Guide { vertical: false, at: p[1], pivot: p[0], turn: 0.0, locked: self.locked };
        } else {
            self.turn = a - if self.vertical { 90.0 } else { 0.0 };
        }
    }

    /// Where it crosses `rect` (a screen rectangle), given how the world maps to the screen.
    pub fn ends_in(&self, rect: Rect, to_screen: impl Fn(P) -> egui::Pos2) -> Option<[egui::Pos2; 2]> {
        let o = to_screen(self.point());
        let far = to_screen({
            let (p, d) = (self.point(), self.dir());
            [p[0] + d[0], p[1] + d[1]]
        });
        let d = far - o;
        if d.length() < 1e-9 {
            return None;
        }
        let d = d / d.length();
        let reach = rect.width() + rect.height() + (o - rect.center()).length();
        let (a, b) = (o - d * reach, o + d * reach);
        Some([a, b])
    }
}

/// A problem found by the vector validator, with where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IssueKind {
    ZeroLength,
    Overlap,
    Intersection,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Issue {
    pub kind: IssueKind,
    pub at: P,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DimKind {
    Length,
    Vertical,
    Horizontal,
}

/// Which way an edge alignment goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

/// How the envelope around the shapes is defined.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EnvelopeKind {
    BoundingBox,
    OneCurve,
    TwoCurves,
}

/// What a shape is, judged from its geometry so imported or scaled shapes count too.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Class {
    Circle { d: f64 },
    Rectangle { w: f64, h: f64 },
    Other { w: f64, h: f64 },
}

impl Class {
    pub fn same_as(&self, other: &Class, tol: f64) -> bool {
        let near = |a: f64, b: f64| (a - b).abs() <= tol;
        match (self, other) {
            (Class::Circle { d: a }, Class::Circle { d: b }) => near(*a, *b),
            (Class::Rectangle { w: a, h: b }, Class::Rectangle { w: c, h: d })
            | (Class::Other { w: a, h: b }, Class::Other { w: c, h: d }) => near(*a, *c) && near(*b, *d),
            _ => false,
        }
    }

    pub fn describe(&self, unit: &str) -> String {
        let n = |v: f64| toolpath::trim((v * 10_000.0).round() / 10_000.0);
        match self {
            Class::Circle { d } => tf!("Circle, diameter {} {unit}", n(*d)),
            Class::Rectangle { w, h } => tf!("Rectangle {} x {} {unit}", n(*w), n(*h)),
            Class::Other { w, h } => tf!("Shape {} x {} {unit}", n(*w), n(*h)),
        }
    }
}

fn is_nothing(v: &f64) -> bool {
    *v == 0.0
}
