//! Breaking a shape at a node, and joining two ends.

use super::picks::live_picked_nodes;
use super::the_picked_node;
use crate::bezier::Joint;
use crate::i18n::tr;
use crate::project::shapes::points::Cut;
use crate::project::Vector;
use crate::ui::app::*;
use crate::ui::drawing::constraints::RulesState;
use crate::ui::icons::Icon;

impl Tool2 {
    /// Joins the two picked ends: two curves become one, or a curve's own ends close it.
    pub(in crate::ui) fn join_ends(self, work: &mut Work, rules: &mut RulesState, how: Joint) {
        let Some([(a, ka), (b, kb)]) = self.ends_to_join(work) else { return };
        let anchors_of = |id: u64| Some(work.doc.vectors.iter().find(|v| v.id() == id)?.anchors()?.0);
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
        rules.keep(work, |work| {
            if a != b {
                work.doc.vectors.retain(|v| v.id() != b);
            }
            if let Some(v) = work.doc.vectors.iter_mut().find(|v| v.id() == a) {
                v.set_curve(anchors, closed);
            }
        });
        work.selection.shapes = vec![a];
        work.selection.picked_nodes.clear();
        work.notices.status = if closed { tr("Line closed.").into() } else { tr("The two lines are now one.").into() };
    }

    /// The two ends of open curves to join: exactly two points picked, each ending a curve.
    pub(in crate::ui) fn ends_to_join(self, work: &Work) -> Option<[(u64, usize); 2]> {
        if self != Tool2::Nodes {
            return None;
        }
        let picked = live_picked_nodes(work);
        let [a, b] = picked.as_slice() else { return None };
        let ends = |(id, k): (u64, usize)| {
            work.doc
                .vectors
                .iter()
                .any(|v| v.id() == id && v.anchors().is_some_and(|(a, closed)| !closed && a.len() >= 2 && (k == 0 || k + 1 == a.len())))
        };
        (ends(*a) && ends(*b)).then_some([*a, *b])
    }
}

/// The ways of joining two ends, with their pictures and names.
pub(crate) fn joints() -> [(Joint, Icon, &'static str); 3] {
    [
        (Joint::Straight, Icon::Lines, tr("Join the ends with a straight line")),
        (Joint::Curved, Icon::Curve, tr("Join the ends with a curve")),
        (Joint::Middle, Icon::Join, tr("Join the ends halfway")),
    ]
}

/// Cuts the curve at the picked point: a closed curve opens there, an open one becomes two
/// shapes, each ending at that point.
pub(super) fn break_at_picked_node(work: &mut Work) {
    let Some((id, k)) = the_picked_node(work) else {
        work.notices.status = tr("Pick the one point to cut the line at.").into();
        return;
    };
    let Some((anchors, closed)) = work.doc.vectors.iter().find(|v| v.id() == id).and_then(Vector::anchors) else { return };
    let Some(cut) = Cut::at(&anchors, closed, k) else {
        work.notices.status = tr("That point already ends the line.").into();
        return;
    };
    work.checkpoint();
    let other = cut.apply(&mut work.doc, id);
    work.selection.picked_nodes.clear();
    if let Some(other) = other {
        work.selection.shapes = vec![id, other];
        work.notices.status = tr("Line cut in two at the point.").into();
    } else {
        work.notices.status = tr("Line opened at the point.").into();
    }
}
