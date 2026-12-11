//! Turning lines into curves with points, and closing or opening them.

use super::Shapes;
use crate::geometry::{bezier, geom};
use crate::project::{Doc, Prim, Vector};

impl Doc {
    /// Which of these shapes can become curves with points: one line each, not curves already, and
    /// with no drawing rule on them.
    pub fn can_become_curves(&self, ids: &[u64]) -> Vec<u64> {
        self.vectors
            .iter()
            .filter(|v| {
                ids.contains(&v.id)
                    && v.members.is_empty()
                    && v.paths.len() == 1
                    && v.paths[0].pts.len() >= 2
                    && !matches!(v.prim, Prim::Bezier { .. })
            })
            .filter(|v| !self.has_rules(v.id))
            .map(|v| v.id)
            .collect()
    }

    /// Makes these shapes curves with points: corners where they turn sharply, smooth points where
    /// they bend.
    pub fn make_curves(&mut self, ids: &[u64]) {
        for v in self.vectors.iter_mut().filter(|v| ids.contains(&v.id)) {
            let path = &v.paths[0];
            let anchors = bezier::from_points(&path.pts, path.closed);
            let closed = path.closed && anchors.len() >= 3;
            v.set_curve(anchors, closed);
        }
        self.forget_how_drawn(ids);
    }

    /// Gives these shapes other lines, each as its points and whether it's a loop.
    pub fn redraw_lines(&mut self, lines: Vec<(u64, Vec<bezier::Anchor>, bool)>) {
        for (id, anchors, closed) in lines {
            if let Some(v) = self.vectors.iter_mut().find(|v| v.id == id) {
                v.set_curve(anchors, closed);
            }
            self.forget_how_drawn(&[id]);
        }
    }
}

impl Vector {
    /// Closes an open curve, its ends joined by a straight piece, or opens a closed one between its
    /// last point and its first. Whether it was closed.
    fn toggle_closed(&mut self) -> bool {
        let Prim::Bezier { anchors, closed } = &mut self.prim else { return false };
        let mut closed_now = false;
        if *closed {
            // Opened: the piece back to the start goes; a copy of the first point ends it.
            let mut end = anchors[0];
            end.on = end.at;
            end.smooth = false;
            anchors[0].back = anchors[0].at;
            anchors[0].smooth = false;
            if let Some(last) = anchors.last_mut() {
                last.on = last.at;
                last.smooth = false;
            }
            anchors.push(end);
            *closed = false;
        } else if anchors.len() >= 2 {
            // Ends on the same spot become one point; otherwise a straight piece joins them.
            let (s, e) = (anchors[0].at, anchors[anchors.len() - 1].at);
            if (s[0] - e[0]).hypot(s[1] - e[1]) < geom::SAME && anchors.len() > 2 {
                // More than two anchors, checked just above.
                let last = anchors.pop().unwrap();
                anchors[0].back = last.back;
            }
            *closed = anchors.len() >= 2;
            closed_now = true;
        }
        self.paths = self.prim.paths();
        closed_now
    }
}

impl Shapes {
    /// Closes the open curves among these, or opens the closed ones. How many were closed.
    pub fn toggle_closed(&mut self, ids: &[u64]) -> usize {
        self.iter_mut().filter(|v| ids.contains(&v.id)).map(Vector::toggle_closed).filter(|closed| *closed).count()
    }
}
