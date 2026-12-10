//! The kinds of rule: their names, what each asks to be clicked, and their pictures.

use crate::ui::drawing::types::{Elem, Want};
use crate::ui::icons::Icon;
use serde::{Deserialize, Serialize};

/// The rules offered as relations; dimensions have their own tool.
pub(in crate::ui::drawing) const RELATIONS: [Kind; 14] = [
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
            Kind::Coincident => crate::i18n::tr("Coincident"),
            Kind::Concentric => crate::i18n::tr("Concentric"),
            Kind::Horizontal => crate::i18n::tr("Horizontal"),
            Kind::Vertical => crate::i18n::tr("Vertical"),
            Kind::Parallel => crate::i18n::tr("Parallel"),
            Kind::Perpendicular => crate::i18n::tr("Perpendicular"),
            Kind::Equal => crate::i18n::tr("Equal"),
            Kind::Tangent => crate::i18n::tr("Tangent"),
            Kind::Midpoint => crate::i18n::tr("Midpoint"),
            Kind::Fixed => crate::i18n::tr("Fixed"),
            Kind::Distance => crate::i18n::tr("Distance"),
            Kind::Diameter => crate::i18n::tr("Diameter"),
            Kind::Angle => crate::i18n::tr("Angle"),
            Kind::Collinear => crate::i18n::tr("Collinear"),
            Kind::PointOnLine => crate::i18n::tr("Point on Line"),
            Kind::PointOnCircle => crate::i18n::tr("Point on Circle"),
            Kind::Symmetric => crate::i18n::tr("Symmetric"),
            Kind::DistanceX => crate::i18n::tr("Horizontal Distance"),
            Kind::DistanceY => crate::i18n::tr("Vertical Distance"),
            Kind::LineDistance => crate::i18n::tr("Distance to Line"),
            Kind::Radius => crate::i18n::tr("Radius"),
            Kind::Keep => crate::i18n::tr("Fillet Size"),
        }
    }

    pub fn prompt(self) -> &'static str {
        match self {
            Kind::Coincident => crate::i18n::tr("Click two points to join them."),
            Kind::Concentric => crate::i18n::tr("Click two circles to share one centre."),
            Kind::Horizontal => crate::i18n::tr("Click a line, or two points, to level them."),
            Kind::Vertical => crate::i18n::tr("Click a line, or two points, to line them up vertically."),
            Kind::Parallel => crate::i18n::tr("Click two lines."),
            Kind::Perpendicular => crate::i18n::tr("Click two lines to set them square."),
            Kind::Equal => crate::i18n::tr("Click two lines or two circles to make them the same size."),
            Kind::Tangent => crate::i18n::tr("Click a line and a circle, or two circles, to make them touch."),
            Kind::Midpoint => crate::i18n::tr("Click a point, then the line whose middle it should sit on."),
            Kind::Fixed => crate::i18n::tr("Click a point or a circle to lock it where it is."),
            Kind::Distance => crate::i18n::tr("Click two points, or one line, to set a distance."),
            Kind::Diameter => crate::i18n::tr("Click a circle to set its diameter."),
            Kind::Angle => crate::i18n::tr("Click two lines to set the angle between them."),
            Kind::Collinear => crate::i18n::tr("Click two lines to put them on one straight line."),
            Kind::PointOnLine => crate::i18n::tr("Click a point, then a line it should stay on."),
            Kind::PointOnCircle => crate::i18n::tr("Click a point, then a circle it should stay on."),
            Kind::Symmetric => crate::i18n::tr("Click two points, then the line they mirror across."),
            Kind::DistanceX => crate::i18n::tr("Click two points to set how far apart they are across."),
            Kind::DistanceY => crate::i18n::tr("Click two points to set how far apart they are up and down."),
            Kind::LineDistance => crate::i18n::tr("Click a point, then a line, to set the gap between them."),
            Kind::Radius => crate::i18n::tr("Click a circle to set its radius."),
            Kind::Keep => "",
        }
    }

    /// What the next click should be, with `done` elements already picked.
    pub fn want(self, done: &[Elem]) -> Option<Want> {
        match (self, done.len()) {
            (Kind::Coincident, 0 | 1) => Some(Want::Point),
            (Kind::Concentric, 0 | 1) | (Kind::Diameter | Kind::Radius, 0) => Some(Want::Circle),
            (Kind::Horizontal | Kind::Vertical | Kind::DistanceX | Kind::DistanceY, 0) => Some(Want::PointOrLine),
            (Kind::Horizontal | Kind::Vertical | Kind::DistanceX | Kind::DistanceY, 1) if !matches!(done[0], Elem::Seg { .. }) => {
                Some(Want::Point)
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
            (Kind::Distance, 1) if !matches!(done[0], Elem::Seg { .. }) => Some(Want::Point),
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
        let lines: Vec<Elem> = picks.iter().filter(|e| matches!(e, Elem::Seg { .. })).copied().collect();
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
            (Kind::Parallel | Kind::Perpendicular | Kind::Collinear | Kind::Angle, 0, 2, 0) => Some(lines),
            (Kind::Equal, 0, 2, 0) => Some(lines),
            (Kind::Equal, 0, 0, 2) => Some(rounds),
            (Kind::Tangent, 0, 1, 1) => Some(vec![lines[0], rounds[0]]),
            (Kind::Tangent, 0, 0, 2) => Some(rounds),
            (Kind::Midpoint | Kind::PointOnLine, 1, 1, 0) => Some(vec![points[0], lines[0]]),
            (Kind::Midpoint | Kind::PointOnLine, 0, 1, 1) => Some(vec![as_centre(rounds[0]), lines[0]]),
            (Kind::PointOnCircle, 1, 0, 1) => Some(vec![points[0], rounds[0]]),
            (Kind::Symmetric, 2, 1, 0) => Some(vec![points[0], points[1], lines[0]]),
            (Kind::Symmetric, 0, 1, 2) => Some(vec![as_centre(rounds[0]), as_centre(rounds[1]), lines[0]]),
            (Kind::Fixed, 1, 0, 0) => Some(points),
            (Kind::Fixed, 0, 0, 1) => Some(vec![as_centre(rounds[0])]),
            _ => None,
        }
    }
}

pub(in crate::ui::drawing) fn relation_icon(kind: Kind) -> Icon {
    match kind {
        Kind::Coincident => Icon::RCoincident,
        Kind::Horizontal => Icon::RHorizontal,
        Kind::Vertical => Icon::RVertical,
        Kind::Parallel => Icon::RParallel,
        Kind::Perpendicular => Icon::RPerpendicular,
        Kind::Equal => Icon::REqual,
        Kind::Collinear => Icon::RCollinear,
        Kind::Tangent => Icon::RTangent,
        Kind::Concentric => Icon::RConcentric,
        Kind::Midpoint => Icon::RMidpoint,
        Kind::PointOnLine | Kind::PointOnCircle => Icon::RPointOn,
        Kind::Symmetric => Icon::RSymmetric,
        Kind::Fixed => Icon::RFixed,
        Kind::Angle => Icon::RAngle,
        _ => Icon::RDimension,
    }
}
