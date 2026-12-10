//! Breaking a shape at a node, and joining two ends.

use crate::bezier::Joint;
use crate::i18n::tr;
use crate::ui::app::*;
use crate::ui::icons::Icon;

/// The ways of joining two ends, with their pictures and names.
pub(crate) fn joints() -> [(Joint, Icon, &'static str); 3] {
    [
        (Joint::Straight, Icon::Lines, tr("Join the ends with a straight line")),
        (Joint::Curved, Icon::Curve, tr("Join the ends with a curve")),
        (Joint::Middle, Icon::Join, tr("Join the ends halfway")),
    ]
}

impl App {
    /// Cuts the curve at the picked point: a closed curve opens there, an open one becomes two
    /// shapes, each ending at that point.
    pub(super) fn break_at_picked_node(&mut self) {
        let Some((id, k)) = self.the_picked_node() else {
            self.status = tr("Pick the one point to cut the line at.").into();
            return;
        };
        let Some(vi) = self.doc.vectors.iter().position(|v| v.id == id) else { return };
        let Prim::Bezier { anchors, closed } = self.doc.vectors[vi].prim.clone() else { return };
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
            self.checkpoint();
            let v = &mut self.doc.vectors[vi];
            v.prim = Prim::Bezier { anchors: list, closed: false };
            v.paths = v.prim.paths();
            self.picked_nodes.clear();
            self.status = tr("Line opened at the point.").into();
            return;
        }
        if k == 0 || k + 1 >= n {
            self.status = tr("That point already ends the line.").into();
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
        self.checkpoint();
        let layer = self.doc.vectors[vi].layer;
        let v = &mut self.doc.vectors[vi];
        v.prim = Prim::Bezier { anchors: first, closed: false };
        v.paths = v.prim.paths();
        let prim = Prim::Bezier { anchors: second, closed: false };
        let other = self.doc.add_vector(prim.paths(), prim);
        if let Some(o) = self.doc.vectors.iter_mut().find(|v| v.id == other) {
            o.layer = layer;
        }
        self.selected = vec![id, other];
        self.picked_nodes.clear();
        self.status = tr("Line cut in two at the point.").into();
    }

    /// The two ends of open curves to join: exactly two points picked, each ending a curve.
    pub(crate) fn ends_to_join(&self) -> Option<[(u64, usize); 2]> {
        if self.tool != Tool2::Nodes {
            return None;
        }
        let picked = self.live_picked_nodes();
        let [a, b] = picked.as_slice() else { return None };
        let ends = |(id, k): (u64, usize)| {
            self.doc.vectors.iter().any(|v| {
                v.id == id && matches!(&v.prim, Prim::Bezier { anchors, closed: false } if anchors.len() >= 2 && (k == 0 || k + 1 == anchors.len()))
            })
        };
        (ends(*a) && ends(*b)).then_some([*a, *b])
    }

    /// Joins the two picked ends: two curves become one, or a curve's own ends close it.
    pub(crate) fn join_ends(&mut self, how: Joint) {
        let Some([(a, ka), (b, kb)]) = self.ends_to_join() else { return };
        let anchors_of = |app: &App, id: u64| match app.doc.vectors.iter().find(|v| v.id == id).map(|v| &v.prim) {
            Some(Prim::Bezier { anchors, .. }) => Some(anchors.clone()),
            _ => None,
        };
        let (Some(first), Some(second)) = (anchors_of(self, a), anchors_of(self, b)) else { return };
        let (anchors, closed) = if a == b {
            let Some(loop_) = crate::bezier::close(&first, how) else {
                self.status = tr("These two ends would enclose nothing.").into();
                return;
            };
            (loop_, true)
        } else {
            // The first runs up to its picked end, the second away from its own.
            let first = if ka == 0 { crate::bezier::reversed(&first) } else { first };
            let second = if kb == 0 { second } else { crate::bezier::reversed(&second) };
            (crate::bezier::join(&first, &second, how), false)
        };
        self.checkpoint();
        self.keep_rules(|app| {
            if a != b {
                app.doc.vectors.retain(|v| v.id != b);
            }
            if let Some(v) = app.doc.vectors.iter_mut().find(|v| v.id == a) {
                v.prim = Prim::Bezier { anchors, closed };
                v.paths = v.prim.paths();
            }
        });
        self.selected = vec![a];
        self.picked_nodes.clear();
        self.status = if closed { tr("Line closed.").into() } else { tr("The two lines are now one.").into() };
    }
}
