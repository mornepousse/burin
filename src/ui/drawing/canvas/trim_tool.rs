//! `TrimTool`: a sweep of the Trim tool, where everything crossed is trimmed, as one undo.

use super::{Camera2d, PointerNow};
use crate::geom::{self, P};
use crate::ui::app::{DrawingBoard, Work};
use crate::ui::drawing::edit::trimming::trim_at;
use egui::Pos2;

/// The Trim tool: the sweep under way, if any.
#[derive(Default)]
pub(crate) struct TrimTool {
    stroke: Option<TrimStroke>,
}

/// A press-and-sweep with the Trim tool.
#[derive(Debug)]
struct TrimStroke {
    last: Pos2,
    undo_mark: usize,
    trail: Vec<Pos2>,
    trimmed: usize,
}

impl TrimTool {
    /// A sweep is under way.
    fn sweeping(&self) -> bool {
        self.stroke.is_some()
    }

    /// Where the sweep has been, on the screen.
    pub(super) fn trail(&self) -> &[Pos2] {
        self.stroke.as_ref().map_or(&[], |s| &s.trail)
    }

    /// The sweep goes on to `at`: the places to trim, and how near each a line must be. The moment the
    /// button goes down, what is under the pointer; then what is crossed on the way.
    fn cross(&mut self, work: &Work, camera: &Camera2d, at: Pos2) -> (Vec<P>, f64) {
        let Some(stroke) = &mut self.stroke else {
            self.stroke = Some(TrimStroke { last: at, undo_mark: work.undo.len(), trail: vec![at], trimmed: 0 });
            return (vec![camera.to_world(at)], (8.0 / camera.scale) as f64);
        };
        let last = stroke.last;
        let gap = (at - last).length();
        if gap < 1.0 {
            return (Vec::new(), 0.0);
        }
        stroke.last = at;
        stroke.trail.push(at);
        // A sweep takes only the lines it really crosses, each where it crosses: passing close to a
        // line (or along the one just cut, near where it was crossed) takes nothing.
        let (from, to) = (camera.to_world(last), camera.to_world(at));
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
        (crossed.into_iter().map(|(_, place)| place).collect(), (0.5 / camera.scale) as f64)
    }

    /// One of the places crossed was tried: `hit` when a section went.
    fn tried(&mut self, hit: bool) {
        if let Some(s) = &mut self.stroke {
            s.trimmed += usize::from(hit);
        }
    }

    /// The button is let go.
    fn finish(&mut self, work: &mut Work) {
        let Some(stroke) = self.stroke.take() else { return };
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
}

impl DrawingBoard {
    /// The pointer with the Trim form open: a click trims one section, a sweep all it crosses.
    pub(super) fn handle_trim(&mut self, work: &mut Work, now: &PointerNow) {
        let (down, shift) = now.response.ctx.input(|i| (i.pointer.primary_down(), i.modifiers.shift));
        if down && (self.trim.sweeping() || now.response.is_pointer_button_down_on()) {
            if let Some(p) = now.pointer {
                let (crossed, reach) = self.trim.cross(work, &self.view2d.camera, p);
                for at in crossed {
                    let hit = trim_at(work, &mut self.rules, at, reach, shift);
                    self.trim.tried(hit);
                }
            }
        } else if self.trim.sweeping() {
            self.trim.finish(work);
        } else if now.response.clicked() {
            // Pressed and released within one frame.
            if let Some(p) = now.pointer {
                let at = self.view2d.camera.to_world(p);
                trim_at(work, &mut self.rules, at, (8.0 / self.view2d.camera.scale) as f64, shift);
            }
        }
    }
}
