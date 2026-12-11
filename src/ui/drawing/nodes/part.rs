//! Part of a line, between picked points, made an arc or smoothed; the rest of it stays as it was.

use super::picks::{anchors_of, Part};
use crate::bezier::Anchor;
use crate::cam::toolpath::trim;
use crate::i18n::tr;
use crate::project::{Prim, Units};
use crate::ui::app::*;
use crate::ui::icons::Icon;

/// What the part of a line between picked points can become.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Become {
    Arc,
    Smooth,
}

/// What a part can become, with the pictures and names.
pub(crate) fn becomes() -> [(Become, Icon, &'static str); 2] {
    [(Become::Arc, Icon::Arc, tr("Turn this part into an arc")), (Become::Smooth, Icon::Smooth, tr("Smooth this part"))]
}

impl App {
    /// Whether the picked points mark a part of a line with points between its ends.
    pub(crate) fn can_change_part(&self) -> bool {
        self.picked_parts().iter().any(|p| self.points_inside(*p) > 0)
    }

    /// The lines of those parts.
    pub(in crate::ui::drawing) fn picked_part_lines(&self) -> Vec<Vec<crate::geom::P>> {
        let line = |part: Part| {
            let (anchors, closed) = anchors_of(self.work.doc.vectors.iter().find(|v| v.id == part.id)?)?;
            Some(crate::bezier::part_points(&anchors, closed, part.from, part.to))
        };
        self.picked_parts().into_iter().filter(|p| self.points_inside(*p) > 0).filter_map(line).collect()
    }

    /// How many points a part has between its ends.
    fn points_inside(&self, part: Part) -> usize {
        let n = self.work.doc.vectors.iter().find(|v| v.id == part.id).and_then(anchors_of).map_or(0, |a| a.0.len());
        if part.to > part.from {
            part.to - part.from - 1
        } else {
            (n + part.to - part.from).saturating_sub(1)
        }
    }

    /// Makes the parts of lines between the picked points arcs, or smooths them.
    pub(crate) fn change_parts(&mut self, into: Become) {
        let mut parts: Vec<Part> = self.picked_parts().into_iter().filter(|p| self.points_inside(*p) > 0).collect();
        if parts.is_empty() {
            self.work.notices.status =
                tr("With the point tool, pick the two ends of the part first: click one, then the other with Shift.").into();
            return;
        }
        // A loop's points are numbered anew from a part that goes past its start: that one last.
        parts.sort_by_key(|p| (p.to > p.from, p.from));
        let before = self.work.doc.vectors.clone();
        let mut said = None;
        let mut changed: Vec<(u64, Vec<Anchor>, bool)> = Vec::new();
        while let Some(part) = parts.pop() {
            let known = changed.iter().position(|c| c.0 == part.id);
            let Some((anchors, closed)) = (match known {
                Some(k) => Some((changed[k].1.clone(), changed[k].2)),
                None => before.iter().find(|v| v.id == part.id).and_then(anchors_of),
            }) else {
                continue;
            };
            let had = before.iter().find(|v| v.id == part.id).and_then(anchors_of).map_or(anchors.len(), |a| a.0.len());
            // Points further along may have gone already: a part past the start starts after them.
            let from = if part.to > part.from { part.from } else { part.from + anchors.len() - had };
            let Some((new, words)) = self.changed_part(&anchors, closed, (from, part.to), into) else { continue };
            said = Some(words);
            match known {
                Some(k) => changed[k].1 = new,
                None => changed.push((part.id, new, closed)),
            }
        }
        let Some(said) = said else {
            self.work.notices.status = tr("These points are in a straight line: they make no arc.").into();
            return;
        };
        self.work.checkpoint();
        for (id, anchors, closed) in changed {
            if let Some(v) = self.work.doc.vectors.iter_mut().find(|v| v.id == id) {
                v.prim = Prim::Bezier { anchors, closed };
                v.paths = v.prim.paths();
            }
            self.work.doc.shape_formulas.remove(&id);
            self.work.doc.fillets.retain(|m| m.vector != id);
        }
        self.work.selection.picked_nodes.clear();
        self.work.notices.status = said;
    }

    /// A line's points with one part changed, and what to say of it.
    fn changed_part(&self, anchors: &[Anchor], closed: bool, (from, to): (usize, usize), into: Become) -> Option<(Vec<Anchor>, String)> {
        let how = self.shape_windows.curve_fit.how(self.work.doc.job.units == Units::Mm);
        let unit = self.work.doc.job.unit();
        match into {
            Become::Arc => {
                let (new, r, gap) = crate::fit::arc_part(anchors, closed, from, to, how.tol)?;
                Some((new, tf!("Arc of radius {} {}, at most {} from the points there were.", trim(r), unit, trim(gap))))
            }
            Become::Smooth => {
                let (new, gap) = crate::fit::smooth_part(anchors, closed, from, to, how);
                let gone = anchors.len().saturating_sub(new.len());
                Some((
                    new,
                    tn!(
                        gone,
                        "Smoothed: {} point fewer, at most {} {} from the lines there were.",
                        "Smoothed: {} points fewer, at most {} {} from the lines there were.",
                        gone,
                        trim(gap),
                        unit
                    ),
                ))
            }
        }
    }
}
