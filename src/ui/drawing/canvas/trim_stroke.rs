//! A sweep of the Trim tool: everything it crosses is trimmed, as one undo.

use crate::geom::{self, P};
use crate::ui::app::{DrawingBoard, Work};
use egui::Pos2;

/// A press-and-sweep with the Trim tool: everything it passes over is trimmed, as one undo.
#[derive(Clone, Debug)]
pub(crate) struct TrimStroke {
    last: Pos2,
    undo_mark: usize,
    pub(super) trail: Vec<Pos2>,
    trimmed: usize,
}

impl DrawingBoard {
    pub(super) fn finish_trim_stroke(&mut self, work: &mut Work) {
        let Some(stroke) = self.trim_stroke.take() else { return };
        // However many pieces went, one undo brings them all back.
        work.undo.truncate(stroke.undo_mark + usize::from(stroke.trimmed > 0));
        if stroke.trimmed > 1 && !work.notices.status.contains(crate::i18n::tr("rule")) {
            work.notices.status = tf!("Trimmed {} sections.", stroke.trimmed);
        } else if stroke.trimmed > 0
            && work.notices.status == crate::i18n::tr("That line doesn't cross anything. Hold Shift and click to delete it.")
        {
            work.notices.status = crate::i18n::tr("Ready").into();
        }
    }

    /// Trims under the pointer: the moment the button goes down, then all along the sweep.
    pub(super) fn continue_trim_stroke(&mut self, work: &mut Work, at: Pos2, shift: bool) {
        let Some(stroke) = &self.trim_stroke else {
            self.trim_stroke = Some(TrimStroke { last: at, undo_mark: work.undo.len(), trail: vec![at], trimmed: 0 });
            let world = self.view2d.camera.to_world(at);
            let hit =
                crate::ui::drawing::edit::trimming::trim_at(work, &mut self.rules, world, (8.0 / self.view2d.camera.scale) as f64, shift);
            if let Some(s) = &mut self.trim_stroke {
                s.trimmed += usize::from(hit);
            }
            return;
        };
        let last = stroke.last;
        let gap = (at - last).length();
        if gap < 1.0 {
            return;
        }
        // A sweep takes only the lines it really crosses, each where it crosses: passing close to a
        // line (or along the one just cut, near where it was crossed) takes nothing.
        let (from, to) = (self.view2d.camera.to_world(last), self.view2d.camera.to_world(at));
        let mut crossed: Vec<(f64, P)> = Vec::new();
        for v in work.doc.vectors.iter().filter(|v| work.doc.sight().can_pick(v)) {
            for path in &v.paths {
                for (a, b) in path.segments() {
                    if let Some(t) = geom::segment_cross(from, to, a, b) {
                        crossed.push((t, [from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t]));
                    }
                }
            }
        }
        crossed.sort_by(|x, y| x.0.total_cmp(&y.0));
        let reach = (0.5 / self.view2d.camera.scale) as f64;
        let mut hits = 0;
        for (_, world) in crossed {
            hits += usize::from(crate::ui::drawing::edit::trimming::trim_at(work, &mut self.rules, world, reach, shift));
        }
        if let Some(s) = &mut self.trim_stroke {
            s.last = at;
            s.trail.push(at);
            s.trimmed += hits;
        }
    }
}
