//! Cutting a line at one of its points.

use crate::geometry::bezier::Anchor;
use crate::project::{Doc, Prim};

/// What cutting a line at a point makes of it.
pub enum Cut {
    /// A loop, opened there: it starts and ends at the point.
    Opened(Vec<Anchor>),
    /// Two lines, each ending at the point.
    InTwo(Vec<Anchor>, Vec<Anchor>),
}

impl Cut {
    /// Cuts a line at point `k`; None when the line ends there already.
    pub fn at(anchors: &[Anchor], closed: bool, k: usize) -> Option<Cut> {
        if closed {
            let mut list: Vec<Anchor> = anchors[k..].iter().chain(anchors[..k].iter()).copied().collect();
            let mut end = list[0];
            list[0].back = list[0].at;
            list[0].smooth = false;
            end.on = end.at;
            end.smooth = false;
            list.push(end);
            return Some(Cut::Opened(list));
        }
        if k == 0 || k + 1 >= anchors.len() {
            return None;
        }
        let mut first: Vec<Anchor> = anchors[..=k].to_vec();
        let mut second: Vec<Anchor> = anchors[k..].to_vec();
        if let Some(a) = first.last_mut() {
            a.on = a.at;
            a.smooth = false;
        }
        second[0].back = second[0].at;
        second[0].smooth = false;
        Some(Cut::InTwo(first, second))
    }

    /// Puts what was cut in place of shape `id`. The number of the second line, when there are two.
    pub fn apply(self, doc: &mut Doc, id: u64) -> Option<u64> {
        let (line, rest) = match self {
            Cut::Opened(line) => (line, None),
            Cut::InTwo(first, second) => (first, Some(second)),
        };
        let v = doc.vectors.iter_mut().find(|v| v.id == id)?;
        v.set_curve(line, false);
        let layer = v.layer;
        let prim = Prim::Bezier { anchors: rest?, closed: false };
        let other = doc.add_vector(prim.paths(), prim);
        if let Some(o) = doc.vectors.iter_mut().find(|v| v.id == other) {
            o.layer = layer;
        }
        Some(other)
    }
}
