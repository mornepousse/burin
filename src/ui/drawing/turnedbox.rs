//! The box round the chosen shapes, turned the way they are.

use crate::geom::P;
use crate::project::{shared_turn, spun, TurnedBox};
use crate::ui::app::App;

impl App {
    /// The box round the chosen shapes: turned, when they all are the same way.
    pub(crate) fn turned_box(&self) -> Option<TurnedBox> {
        let angle = shared_turn(self.work.chosen_vectors());
        if angle == 0.0 {
            return self.work.selected_bbox().map(|(lo, hi)| TurnedBox { angle, lo, hi });
        }
        let mut b: Option<(P, P)> = None;
        for p in self.work.chosen_vectors().flat_map(|v| v.paths.iter()).flat_map(|p| p.pts.iter()) {
            let p = spun(*p, -angle);
            b = Some(b.map_or((p, p), |(l, h)| ([l[0].min(p[0]), l[1].min(p[1])], [h[0].max(p[0]), h[1].max(p[1])])));
        }
        b.map(|(lo, hi)| TurnedBox { angle, lo, hi })
    }

    /// The box of the chosen shapes, only when it's turned.
    pub(crate) fn box_turned(&self) -> Option<TurnedBox> {
        self.turned_box().filter(TurnedBox::is_turned)
    }

    /// The chosen shapes' box is straight on the sheet again; the shapes stay as they are.
    pub(crate) fn straighten_box(&mut self) {
        self.work.checkpoint();
        for v in self.work.doc.vectors.iter_mut().filter(|v| self.work.selection.shapes.contains(&v.id)) {
            v.turn = 0.0;
        }
        self.work.dirty = true;
    }
}
