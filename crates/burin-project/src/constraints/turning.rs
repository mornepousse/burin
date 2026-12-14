//! Rules on shapes that were turned: those tied to the sheet's axes turn with them.

use super::{Constraint, Kind};
use crate::{Doc, Elem};

/// Once the shapes `ids` have been turned by `degrees`, turns the rules that lie wholly on them:
/// at a quarter turn horizontal and vertical swap, at a half turn they stay; at any other angle a
/// shape's horizontal and vertical sides become parallel or square to its first one, so a
/// rectangle stays a rectangle. Fixed points stay where they went. Gives how many rules had to go
/// (an up or across distance that no longer means anything turned).
pub fn turn_rules(doc: &mut Doc, ids: &[u64], degrees: f64) -> usize {
    let on_turned = |c: &Constraint| !c.items.is_empty() && c.items.iter().all(|e| ids.contains(&e.vector()));
    let quarters = degrees / 90.0;
    let square = (quarters - quarters.round()).abs() < 1e-9;
    let odd = square && (quarters.round() as i64).rem_euclid(2) == 1;
    let mut kept = Vec::with_capacity(doc.constraints.len());
    let mut dropped = 0;
    // Each shape's first upright or level side, which the others follow.
    let mut reference: Vec<(u64, Kind, Elem)> = Vec::new();
    for mut c in std::mem::take(&mut doc.constraints) {
        if !on_turned(&c) {
            kept.push(c);
            continue;
        }
        match c.kind {
            Kind::Fixed => {
                if let Some(p) = c.items[0].point_in(doc) {
                    c.at = p;
                }
            }
            Kind::Horizontal | Kind::Vertical | Kind::DistanceX | Kind::DistanceY if square => {
                if odd {
                    c.kind = match c.kind {
                        Kind::Horizontal => Kind::Vertical,
                        Kind::Vertical => Kind::Horizontal,
                        Kind::DistanceX => Kind::DistanceY,
                        _ => Kind::DistanceX,
                    };
                }
            }
            Kind::Horizontal | Kind::Vertical => match c.items.as_slice() {
                [side @ Elem::Seg { v, .. }] => match reference.iter().find(|r| r.0 == *v) {
                    Some(&(_, first_kind, first)) => {
                        c.kind = if first_kind == c.kind { Kind::Parallel } else { Kind::Perpendicular };
                        c.items = vec![first, *side];
                    }
                    None => {
                        reference.push((*v, c.kind, *side));
                        continue;
                    }
                },
                _ => {
                    dropped += 1;
                    continue;
                }
            },
            Kind::DistanceX | Kind::DistanceY => match c.items.as_slice() {
                // The side's own run along the axis: its length, if it lay along that axis.
                [side @ Elem::Seg { .. }] => {
                    let length = Kind::Distance.measure(doc, &c.items);
                    if (length - c.value).abs() > 1e-6 * length.max(1.0) {
                        dropped += 1;
                        continue;
                    }
                    c.kind = Kind::Distance;
                    c.items = vec![*side];
                }
                _ => {
                    dropped += 1;
                    continue;
                }
            },
            _ => {}
        }
        kept.push(c);
    }
    doc.constraints = kept;
    dropped
}
