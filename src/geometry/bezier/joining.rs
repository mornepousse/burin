//! Curves run the other way, joined end to end, and closed.

use super::vectors::{add, len, mul, sub, unit};
use super::{drag, refresh_smart, sample, Anchor};
use crate::geometry::geom::P;

/// How two ends of lines are brought together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Joint {
    /// A straight piece between them.
    Straight,
    /// A curved piece that carries on from both lines.
    Curved,
    /// Both moved to the middle between them.
    Middle,
}

/// The same line run the other way.
pub fn reversed(anchors: &[Anchor]) -> Vec<Anchor> {
    anchors.iter().rev().map(|a| Anchor { back: a.on, on: a.back, ..*a }).collect()
}

/// Joins the end of `first` to the start of `second`.
pub fn join(first: &[Anchor], second: &[Anchor], how: Joint) -> Vec<Anchor> {
    let mut out = first.to_vec();
    let mut rest = second.to_vec();
    // Where each line comes from, to carry on its way.
    let before = first.iter().rev().nth(1).map(|a| a.on);
    let after = second.get(1).map(|b| b.back);
    if let (Some(a), Some(b)) = (out.last_mut(), rest.first_mut()) {
        meet(a, b, before, after, how);
        if how == Joint::Middle {
            a.on = b.on;
            rest.remove(0);
        }
    }
    out.append(&mut rest);
    refresh_smart(&mut out, false);
    out
}

/// Closes an open line, its end joined to its start; None when nothing would be enclosed.
pub fn close(anchors: &[Anchor], how: Joint) -> Option<Vec<Anchor>> {
    let mut out = anchors.to_vec();
    if out.len() < 2 {
        return None;
    }
    let (before, after) = (out[out.len() - 2].on, out[1].back);
    let mut last = out.pop()?;
    meet(&mut last, &mut out[0], Some(before), Some(after), how);
    if how == Joint::Middle {
        out[0].back = last.back;
    } else {
        out.push(last);
    }
    refresh_smart(&mut out, true);
    let flat = out.len() < 2 || crate::geometry::geom::signed_area(&sample(&out, true)).abs() < crate::geometry::geom::SAME;
    (!flat).then_some(out)
}

/// Sets the handles (and, for the middle, the places) of two ends about to be joined: `a` ends a
/// line, `b` starts the next. `before` and `after` are what the lines head from and to beyond them.
fn meet(a: &mut Anchor, b: &mut Anchor, before: Option<P>, after: Option<P>, how: Joint) {
    (a.smart, b.smart) = (false, false);
    (a.smooth, b.smooth) = (false, false);
    match how {
        Joint::Straight => (a.on, b.back) = (a.at, b.at),
        Joint::Curved => {
            // Out of each line the way it was going.
            let reach = len(sub(b.at, a.at)) * 0.4;
            let way = |end: P, handle: P, from: Option<P>| {
                let own = sub(end, handle);
                if len(own) > crate::geometry::geom::SAME {
                    unit(own)
                } else {
                    from.map_or([0.0, 0.0], |f| unit(sub(end, f)))
                }
            };
            a.smooth = a.back != a.at;
            b.smooth = b.on != b.at;
            a.on = add(a.at, mul(way(a.at, a.back, before), reach));
            b.back = add(b.at, mul(way(b.at, b.on, after), reach));
        }
        Joint::Middle => {
            let mid = mul(add(a.at, b.at), 0.5);
            drag(a, 0, mid, false);
            drag(b, 0, mid, false);
        }
    }
}
