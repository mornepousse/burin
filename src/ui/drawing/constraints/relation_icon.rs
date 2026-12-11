//! The picture of each kind of rule.

use crate::project::constraints::Kind;
use crate::ui::icons::Icon;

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
