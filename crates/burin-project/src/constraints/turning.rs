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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Prim;
    use burin_geometry::geom::Path;

    fn rule(kind: Kind, items: Vec<Elem>, value: f64) -> Constraint {
        Constraint { kind, items, value, at: [0.0, 0.0], place: [0.0, 0.0], formula: String::new(), driven: false, edges: Vec::new() }
    }

    /// A project with a 10 by 5 rectangle and a second, unrelated one; gives it with their ids.
    fn two_rectangles() -> (Doc, u64, u64) {
        let mut doc = Doc::default();
        let square = |w: f64, h: f64| vec![Path::closed(vec![[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]])];
        let a = doc.add_vector(square(10.0, 5.0), Prim::Free);
        let b = doc.add_vector(square(2.0, 2.0), Prim::Free);
        (doc, a, b)
    }

    #[test]
    fn a_quarter_turn_swaps_across_and_up_and_a_half_turn_leaves_them() {
        let (mut doc, a, b) = two_rectangles();
        let side = Elem::Seg { v: a, path: 0, seg: 0 };
        let other = Elem::Seg { v: b, path: 0, seg: 0 };
        let rules = vec![
            rule(Kind::Horizontal, vec![side], 0.0),
            rule(Kind::DistanceX, vec![side], 10.0),
            rule(Kind::DistanceY, vec![side], 3.0),
            rule(Kind::Vertical, vec![other], 0.0),
        ];
        doc.constraints = rules.clone();
        assert_eq!(turn_rules(&mut doc, &[a], 180.0), 0);
        assert_eq!(doc.constraints, rules, "a half turn changes nothing");
        assert_eq!(turn_rules(&mut doc, &[a], 90.0), 0);
        let kinds: Vec<Kind> = doc.constraints.iter().map(|c| c.kind).collect();
        assert_eq!(kinds, [Kind::Vertical, Kind::DistanceY, Kind::DistanceX, Kind::Vertical], "the other shape's rule stays");
    }

    #[test]
    fn at_another_angle_sides_follow_their_first_and_rules_that_mean_nothing_go() {
        let (mut doc, a, b) = two_rectangles();
        let seg = |s| Elem::Seg { v: a, path: 0, seg: s };
        let node = |n| Elem::Node { v: a, path: 0, node: n };
        let mut fixed = rule(Kind::Fixed, vec![node(2)], 0.0);
        fixed.at = [99.0, 99.0];
        let rules = vec![
            rule(Kind::Horizontal, vec![seg(0)], 0.0),
            rule(Kind::Vertical, vec![seg(1)], 0.0),
            rule(Kind::Horizontal, vec![seg(2)], 0.0),
            rule(Kind::Horizontal, vec![node(0), node(1)], 0.0),
            rule(Kind::DistanceX, vec![seg(0)], 10.0),
            rule(Kind::DistanceY, vec![seg(0)], 3.0),
            rule(Kind::DistanceX, vec![node(0), node(1)], 10.0),
            fixed,
            rule(Kind::Horizontal, vec![Elem::Seg { v: b, path: 0, seg: 0 }], 0.0),
        ];
        doc.constraints = rules;
        // The first level side is only the reference; the three that mean nothing are dropped.
        assert_eq!(turn_rules(&mut doc, &[a], 30.0), 3);
        let got: Vec<(Kind, Vec<Elem>)> = doc.constraints.iter().map(|c| (c.kind, c.items.clone())).collect();
        let expected = vec![
            (Kind::Perpendicular, vec![seg(0), seg(1)]),
            (Kind::Parallel, vec![seg(0), seg(2)]),
            (Kind::Distance, vec![seg(0)]),
            (Kind::Fixed, vec![node(2)]),
            (Kind::Horizontal, vec![Elem::Seg { v: b, path: 0, seg: 0 }]),
        ];
        assert_eq!(got, expected);
        assert_eq!(doc.constraints[3].at, [10.0, 5.0], "a fixed point stays where it went");
    }
}
