//! Breaking a shape at a node, and joining two ends.

use super::anchors_of;
use crate::bezier::Joint;
use crate::i18n::tr;
use crate::project::Prim;
use crate::ui::app::*;
use crate::ui::drawing::nodes::picks::live_picked_nodes;
use crate::ui::drawing::nodes::the_picked_node;
use crate::ui::icons::Icon;

/// The ways of joining two ends, with their pictures and names.
pub(crate) fn joints() -> [(Joint, Icon, &'static str); 3] {
    [
        (Joint::Straight, Icon::Lines, tr("Join the ends with a straight line")),
        (Joint::Curved, Icon::Curve, tr("Join the ends with a curve")),
        (Joint::Middle, Icon::Join, tr("Join the ends halfway")),
    ]
}

impl DrawingBoard {
    /// The two ends of open curves to join: exactly two points picked, each ending a curve.
    pub(in crate::ui) fn ends_to_join(&self, work: &Work) -> Option<[(u64, usize); 2]> {
        if self.tool != Tool2::Nodes {
            return None;
        }
        let picked = live_picked_nodes(work);
        let [a, b] = picked.as_slice() else { return None };
        let ends = |(id, k): (u64, usize)| {
            work.doc
                .vectors
                .iter()
                .any(|v| v.id == id && anchors_of(v).is_some_and(|(a, closed)| !closed && a.len() >= 2 && (k == 0 || k + 1 == a.len())))
        };
        (ends(*a) && ends(*b)).then_some([*a, *b])
    }

    /// Joins the two picked ends: two curves become one, or a curve's own ends close it.
    pub(in crate::ui) fn join_ends(&mut self, work: &mut Work, how: Joint) {
        let Some([(a, ka), (b, kb)]) = self.ends_to_join(work) else { return };
        let anchors_of = |id: u64| Some(anchors_of(work.doc.vectors.iter().find(|v| v.id == id)?)?.0);
        let (Some(first), Some(second)) = (anchors_of(a), anchors_of(b)) else { return };
        let (anchors, closed) = if a == b {
            let Some(loop_) = crate::bezier::close(&first, how) else {
                work.notices.status = tr("These two ends would enclose nothing.").into();
                return;
            };
            (loop_, true)
        } else {
            // The first runs up to its picked end, the second away from its own.
            let first = if ka == 0 { crate::bezier::reversed(&first) } else { first };
            let second = if kb == 0 { second } else { crate::bezier::reversed(&second) };
            (crate::bezier::join(&first, &second, how), false)
        };
        work.checkpoint();
        self.rules.keep(work, |work| {
            if a != b {
                work.doc.vectors.retain(|v| v.id != b);
            }
            if let Some(v) = work.doc.vectors.iter_mut().find(|v| v.id == a) {
                v.prim = Prim::Bezier { anchors, closed };
                v.paths = v.prim.paths();
            }
        });
        work.selection.shapes = vec![a];
        work.selection.picked_nodes.clear();
        work.notices.status = if closed { tr("Line closed.").into() } else { tr("The two lines are now one.").into() };
    }
}

/// Cuts the curve at the picked point: a closed curve opens there, an open one becomes two
/// shapes, each ending at that point.
pub(super) fn break_at_picked_node(work: &mut Work) {
    let Some((id, k)) = the_picked_node(work) else {
        work.notices.status = tr("Pick the one point to cut the line at.").into();
        return;
    };
    let Some(vi) = work.doc.vectors.iter().position(|v| v.id == id) else { return };
    let Some((anchors, closed)) = anchors_of(&work.doc.vectors[vi]) else { return };
    let n = anchors.len();
    if closed {
        // Opened at the point: it starts and ends there.
        let mut list: Vec<crate::bezier::Anchor> = anchors[k..].iter().chain(anchors[..k].iter()).copied().collect();
        let mut end = list[0];
        list[0].back = list[0].at;
        list[0].smooth = false;
        end.on = end.at;
        end.smooth = false;
        list.push(end);
        work.checkpoint();
        let v = &mut work.doc.vectors[vi];
        v.prim = Prim::Bezier { anchors: list, closed: false };
        v.paths = v.prim.paths();
        work.selection.picked_nodes.clear();
        work.notices.status = tr("Line opened at the point.").into();
        return;
    }
    if k == 0 || k + 1 >= n {
        work.notices.status = tr("That point already ends the line.").into();
        return;
    }
    let mut first: Vec<crate::bezier::Anchor> = anchors[..=k].to_vec();
    let mut second: Vec<crate::bezier::Anchor> = anchors[k..].to_vec();
    if let Some(a) = first.last_mut() {
        a.on = a.at;
        a.smooth = false;
    }
    second[0].back = second[0].at;
    second[0].smooth = false;
    work.checkpoint();
    let layer = work.doc.vectors[vi].layer;
    let v = &mut work.doc.vectors[vi];
    v.prim = Prim::Bezier { anchors: first, closed: false };
    v.paths = v.prim.paths();
    let prim = Prim::Bezier { anchors: second, closed: false };
    let other = work.doc.add_vector(prim.paths(), prim);
    if let Some(o) = work.doc.vectors.iter_mut().find(|v| v.id == other) {
        o.layer = layer;
    }
    work.selection.shapes = vec![id, other];
    work.selection.picked_nodes.clear();
    work.notices.status = tr("Line cut in two at the point.").into();
}
