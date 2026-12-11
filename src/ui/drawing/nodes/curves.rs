//! Turning the picked shapes' lines into curves, and closing or opening them.

use crate::i18n::tr;
use crate::project::Prim;
use crate::ui::app::*;

impl App {
    /// The selected shapes that can become curves with points: one line each, not curves already,
    /// and with no drawing rule on them.
    pub(super) fn convertible_to_curves(&self) -> Vec<u64> {
        self.work
            .doc
            .vectors
            .iter()
            .filter(|v| {
                self.work.selection.shapes.contains(&v.id)
                    && v.members.is_empty()
                    && v.paths.len() == 1
                    && v.paths[0].pts.len() >= 2
                    && !matches!(v.prim, Prim::Bezier { .. })
            })
            .filter(|v| !self.work.doc.constraints.iter().any(|c| c.items.iter().any(|e| e.vector() == v.id)))
            .map(|v| v.id)
            .collect()
    }

    /// Makes the selected shapes curves with points, to edit with this tool: corners where they
    /// turn sharply, smooth points where they bend.
    pub(super) fn convert_to_curves(&mut self) {
        let ids = self.convertible_to_curves();
        if ids.is_empty() {
            self.work.notices.status = tr("Select shapes made of one line, with no drawing rule on them.").into();
            return;
        }
        self.work.checkpoint();
        for v in self.work.doc.vectors.iter_mut().filter(|v| ids.contains(&v.id)) {
            let path = &v.paths[0];
            let anchors = crate::bezier::from_points(&path.pts, path.closed);
            v.prim = Prim::Bezier { closed: path.closed && anchors.len() >= 3, anchors };
            v.paths = v.prim.paths();
        }
        // What they were drawn with no longer applies.
        for id in &ids {
            self.work.doc.shape_formulas.remove(id);
        }
        self.work.doc.fillets.retain(|m| !ids.contains(&m.vector));
        self.work.notices.status = tn!(ids.len(), "{} shape made a curve with points.", "{} shapes made curves with points.", ids.len());
    }

    /// Closes the selected open curves (their ends joined by a straight piece), or opens a closed
    /// one between its last point and its first.
    pub(super) fn toggle_closed_curves(&mut self) {
        let ids: Vec<u64> = self
            .work
            .chosen_vectors()
            .filter(|v| matches!(&v.prim, Prim::Bezier { anchors, .. } if anchors.len() >= 2))
            .map(|v| v.id)
            .collect();
        if ids.is_empty() {
            return;
        }
        self.work.checkpoint();
        let mut closed_now = 0;
        for v in self.work.doc.vectors.iter_mut().filter(|v| ids.contains(&v.id)) {
            if let Prim::Bezier { anchors, closed } = &mut v.prim {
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
                } else if anchors.len() >= 3 || anchors.len() == 2 {
                    // Ends on the same spot become one point; otherwise a straight piece joins them.
                    let (s, e) = (anchors[0].at, anchors[anchors.len() - 1].at);
                    if (s[0] - e[0]).hypot(s[1] - e[1]) < crate::geom::SAME && anchors.len() > 2 {
                        // More than two anchors, checked just above.
                        let last = anchors.pop().unwrap();
                        anchors[0].back = last.back;
                    }
                    *closed = anchors.len() >= 2;
                    closed_now += 1;
                }
            }
            v.paths = v.prim.paths();
        }
        self.work.selection.picked_nodes.clear();
        self.work.notices.status = if closed_now > 0 { tr("Line closed.").into() } else { tr("Line opened.").into() };
    }
}
