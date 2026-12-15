//! The kinds of rule: their names, what each asks to be clicked, and their pictures.

use super::want::Want;
use crate::Elem;
use serde::{Deserialize, Serialize};

/// The rules offered as relations; dimensions have their own tool.
pub const RELATIONS: [Kind; 14] = [
    Kind::Coincident,
    Kind::Horizontal,
    Kind::Vertical,
    Kind::Parallel,
    Kind::Perpendicular,
    Kind::Equal,
    Kind::Collinear,
    Kind::Tangent,
    Kind::Concentric,
    Kind::Midpoint,
    Kind::PointOnLine,
    Kind::PointOnCircle,
    Kind::Symmetric,
    Kind::Fixed,
];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Kind {
    Coincident,
    Concentric,
    Horizontal,
    Vertical,
    Parallel,
    Perpendicular,
    Equal,
    Tangent,
    Midpoint,
    Fixed,
    Distance,
    Diameter,
    Angle,
    Collinear,
    PointOnLine,
    PointOnCircle,
    Symmetric,
    DistanceX,
    DistanceY,
    LineDistance,
    Radius,
    /// Holds a fillet's two ends the same distance apart, so the rounded corner keeps its size.
    Keep,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Coincident => burin_base::i18n::tr("Coincident"),
            Kind::Concentric => burin_base::i18n::tr("Concentric"),
            Kind::Horizontal => burin_base::i18n::tr("Horizontal"),
            Kind::Vertical => burin_base::i18n::tr("Vertical"),
            Kind::Parallel => burin_base::i18n::tr("Parallel"),
            Kind::Perpendicular => burin_base::i18n::tr("Perpendicular"),
            Kind::Equal => burin_base::i18n::tr("Equal"),
            Kind::Tangent => burin_base::i18n::tr("Tangent"),
            Kind::Midpoint => burin_base::i18n::tr("Midpoint"),
            Kind::Fixed => burin_base::i18n::tr("Fixed"),
            Kind::Distance => burin_base::i18n::tr("Distance"),
            Kind::Diameter => burin_base::i18n::tr("Diameter"),
            Kind::Angle => burin_base::i18n::tr("Angle"),
            Kind::Collinear => burin_base::i18n::tr("Collinear"),
            Kind::PointOnLine => burin_base::i18n::tr("Point on Line"),
            Kind::PointOnCircle => burin_base::i18n::tr("Point on Circle"),
            Kind::Symmetric => burin_base::i18n::tr("Symmetric"),
            Kind::DistanceX => burin_base::i18n::tr("Horizontal Distance"),
            Kind::DistanceY => burin_base::i18n::tr("Vertical Distance"),
            Kind::LineDistance => burin_base::i18n::tr("Distance to Line"),
            Kind::Radius => burin_base::i18n::tr("Radius"),
            Kind::Keep => burin_base::i18n::tr("Fillet Size"),
        }
    }

    pub fn prompt(self) -> &'static str {
        match self {
            Kind::Coincident => burin_base::i18n::tr("Click two points to join them."),
            Kind::Concentric => burin_base::i18n::tr("Click two circles to share one centre."),
            Kind::Horizontal => burin_base::i18n::tr(
                "Click a line, or two points, to level them. A point then a line levels the point with the line's middle.",
            ),
            Kind::Vertical => burin_base::i18n::tr(
                "Click a line, or two points, to line them up vertically. A point then a line lines the point up with the line's middle.",
            ),
            Kind::Parallel => burin_base::i18n::tr("Click two lines."),
            Kind::Perpendicular => burin_base::i18n::tr("Click two lines to set them square."),
            Kind::Equal => burin_base::i18n::tr("Click two lines or two circles to make them the same size."),
            Kind::Tangent => burin_base::i18n::tr("Click a line and a circle, or two circles, to make them touch."),
            Kind::Midpoint => burin_base::i18n::tr("Click a point, then the line whose middle it should sit on."),
            Kind::Fixed => burin_base::i18n::tr("Click a point or a circle to lock it where it is."),
            Kind::Distance => burin_base::i18n::tr("Click two points, or one line, to set a distance."),
            Kind::Diameter => burin_base::i18n::tr("Click a circle to set its diameter."),
            Kind::Angle => burin_base::i18n::tr("Click two lines to set the angle between them."),
            Kind::Collinear => burin_base::i18n::tr("Click two lines to put them on one straight line."),
            Kind::PointOnLine => burin_base::i18n::tr("Click a point, then a line it should stay on."),
            Kind::PointOnCircle => burin_base::i18n::tr("Click a point, then a circle it should stay on."),
            Kind::Symmetric => burin_base::i18n::tr("Click two points, then the line they mirror across."),
            Kind::DistanceX => burin_base::i18n::tr("Click two points or lines to set how far apart they are across."),
            Kind::DistanceY => burin_base::i18n::tr("Click two points or lines to set how far apart they are up and down."),
            Kind::LineDistance => burin_base::i18n::tr("Click a point, then a line, to set the gap between them."),
            Kind::Radius => burin_base::i18n::tr("Click a circle to set its radius."),
            Kind::Keep => "",
        }
    }

    /// What the next click should be, with `done` elements already picked.
    pub fn want(self, done: &[Elem]) -> Option<Want> {
        match (self, done.len()) {
            (Kind::Coincident, 0 | 1) => Some(Want::Point),
            (Kind::Concentric, 0 | 1) | (Kind::Diameter | Kind::Radius, 0) => Some(Want::Circle),
            (Kind::Horizontal | Kind::Vertical | Kind::DistanceX | Kind::DistanceY, 0) => Some(Want::PointOrLine),
            // After a point, a point or a line (by its middle); one line alone is itself (level, or
            // its own length).
            (Kind::Horizontal | Kind::Vertical | Kind::DistanceX | Kind::DistanceY, 1)
                if !matches!(done[0], Elem::Seg { .. } | Elem::SheetEdge { .. }) =>
            {
                Some(Want::PointOrLine)
            }
            (Kind::Parallel | Kind::Perpendicular | Kind::Angle | Kind::Collinear, 0 | 1) => Some(Want::Line),
            (Kind::PointOnLine | Kind::LineDistance, 0) | (Kind::PointOnCircle, 0) | (Kind::Symmetric, 0 | 1) => Some(Want::Point),
            (Kind::PointOnLine | Kind::LineDistance, 1) | (Kind::Symmetric, 2) => Some(Want::Line),
            (Kind::PointOnCircle, 1) => Some(Want::Circle),
            (Kind::Equal, 0) => Some(Want::LineOrCircle),
            (Kind::Equal, 1) => Some(if matches!(done[0], Elem::Round { .. }) { Want::Circle } else { Want::Line }),
            (Kind::Tangent, 0) => Some(Want::LineOrCircle),
            (Kind::Tangent, 1) => Some(if matches!(done[0], Elem::Round { .. }) { Want::LineOrCircle } else { Want::Circle }),
            (Kind::Midpoint, 0) => Some(Want::Point),
            (Kind::Midpoint, 1) => Some(Want::Line),
            (Kind::Fixed, 0) => Some(Want::Point),
            (Kind::Distance, 0) => Some(Want::PointOrLine),
            (Kind::Distance, 1) if !matches!(done[0], Elem::Seg { .. } | Elem::SheetEdge { .. }) => Some(Want::Point),
            _ => None,
        }
    }

    pub fn has_value(self) -> bool {
        matches!(
            self,
            Kind::Distance | Kind::DistanceX | Kind::DistanceY | Kind::LineDistance | Kind::Diameter | Kind::Radius | Kind::Angle
        )
    }

    /// The rule's elements in its own order, when `picks` are the right kinds of thing for it.
    pub fn arrange(self, picks: &[Elem]) -> Option<Vec<Elem>> {
        let is_point = |e: &&Elem| matches!(e, Elem::Node { .. } | Elem::Centre { .. });
        let points: Vec<Elem> = picks.iter().filter(is_point).copied().collect();
        let lines: Vec<Elem> = picks.iter().filter(|e| matches!(e, Elem::Seg { .. } | Elem::SheetEdge { .. })).copied().collect();
        let rounds: Vec<Elem> = picks.iter().filter(|e| matches!(e, Elem::Round { .. })).copied().collect();
        let as_centre = |e: Elem| Elem::Centre { v: e.vector() };
        match (self, points.len(), lines.len(), rounds.len()) {
            (Kind::Coincident, 2, 0, 0) => Some(points),
            (Kind::Coincident, 1, 0, 1) => Some(vec![points[0], as_centre(rounds[0])]),
            (Kind::Coincident, 0, 0, 2) => Some(vec![as_centre(rounds[0]), as_centre(rounds[1])]),
            (Kind::Concentric, 0, 0, 2) => Some(rounds),
            (Kind::Horizontal | Kind::Vertical, 0, 1, 0) => Some(lines),
            (Kind::Horizontal | Kind::Vertical, 2, 0, 0) => Some(points),
            (Kind::Horizontal | Kind::Vertical, 0, 0, 2) => Some(vec![as_centre(rounds[0]), as_centre(rounds[1])]),
            // A point and the middle of a line.
            (Kind::Horizontal | Kind::Vertical, 1, 1, 0) => Some(vec![points[0], lines[0]]),
            (Kind::Horizontal | Kind::Vertical, 0, 1, 1) => Some(vec![as_centre(rounds[0]), lines[0]]),
            (Kind::Parallel | Kind::Perpendicular | Kind::Collinear | Kind::Angle, 0, 2, 0) => Some(lines),
            // Several at once: each made equal to the first.
            (Kind::Equal, 0, n, 0) if n >= 2 => Some(lines),
            (Kind::Equal, 0, 0, n) if n >= 2 => Some(rounds),
            (Kind::Tangent, 0, 1, 1) => Some(vec![lines[0], rounds[0]]),
            (Kind::Tangent, 0, 0, 2) => Some(rounds),
            (Kind::Midpoint | Kind::PointOnLine, 1, 1, 0) => Some(vec![points[0], lines[0]]),
            (Kind::Midpoint | Kind::PointOnLine, 0, 1, 1) => Some(vec![as_centre(rounds[0]), lines[0]]),
            (Kind::PointOnCircle, 1, 0, 1) => Some(vec![points[0], rounds[0]]),
            (Kind::Symmetric, 2, 1, 0) => Some(vec![points[0], points[1], lines[0]]),
            (Kind::Symmetric, 0, 1, 2) => Some(vec![as_centre(rounds[0]), as_centre(rounds[1]), lines[0]]),
            (Kind::DistanceX | Kind::DistanceY, 2, 0, 0) | (Kind::DistanceX | Kind::DistanceY, 0, 2, 0) => Some(picks.to_vec()),
            (Kind::DistanceX | Kind::DistanceY, 1, 1, 0) => Some(picks.to_vec()),
            (Kind::DistanceX | Kind::DistanceY, 0, 1, 0) => Some(lines),
            (Kind::Fixed, 1, 0, 0) => Some(points),
            (Kind::Fixed, 0, 0, 1) => Some(vec![as_centre(rounds[0])]),
            _ => None,
        }
    }
}
