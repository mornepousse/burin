//! Part of a line, between picked points, made an arc or smoothed; the rest of it stays as it was.

use super::picks::{anchors_of, Part};
use crate::bezier::Anchor;
use crate::cam::toolpath::trim;
use crate::i18n::tr;
use crate::project::{Prim, Units};
use crate::ui::app::*;
use crate::ui::drawing::curvefit::CurveFitState;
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

impl DrawingBoard {
    /// Whether the picked points mark a part of a line with points between its ends.
    pub(in crate::ui) fn can_change_part(&self, work: &Work) -> bool {
        self.picked_parts(work).iter().any(|p| points_inside(work, *p) > 0)
    }

    /// The lines of those parts.
    pub(in crate::ui) fn picked_part_lines(&self, work: &Work) -> Vec<Vec<crate::geom::P>> {
        let line = |part: Part| {
            let (anchors, closed) = anchors_of(work.doc.vectors.iter().find(|v| v.id == part.id)?)?;
            Some(crate::bezier::part_points(&anchors, closed, part.from, part.to))
        };
        self.picked_parts(work).into_iter().filter(|p| points_inside(work, *p) > 0).filter_map(line).collect()
    }

    /// Makes the parts of lines between the picked points arcs, or smooths them.
    pub(in crate::ui) fn change_parts(&mut self, work: &mut Work, fit: &CurveFitState, into: Become) {
        let mut parts: Vec<Part> = self.picked_parts(work).into_iter().filter(|p| points_inside(work, *p) > 0).collect();
        if parts.is_empty() {
            work.notices.status =
                tr("With the point tool, pick the two ends of the part first: click one, then the other with Shift.").into();
            return;
        }
        // A loop's points are numbered anew from a part that goes past its start: that one last.
        parts.sort_by_key(|p| (p.to > p.from, p.from));
        let before = work.doc.vectors.clone();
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
            let Some((new, words)) = changed_part(work, fit, &anchors, closed, (from, part.to), into) else { continue };
            said = Some(words);
            match known {
                Some(k) => changed[k].1 = new,
                None => changed.push((part.id, new, closed)),
            }
        }
        let Some(said) = said else {
            work.notices.status = tr("These points are in a straight line: they make no arc.").into();
            return;
        };
        work.checkpoint();
        for (id, anchors, closed) in changed {
            if let Some(v) = work.doc.vectors.iter_mut().find(|v| v.id == id) {
                v.prim = Prim::Bezier { anchors, closed };
                v.paths = v.prim.paths();
            }
            work.doc.shape_formulas.remove(&id);
            work.doc.fillets.retain(|m| m.vector != id);
        }
        work.selection.picked_nodes.clear();
        work.notices.status = said;
    }
}

/// How many points a part has between its ends.
fn points_inside(work: &Work, part: Part) -> usize {
    let n = work.doc.vectors.iter().find(|v| v.id == part.id).and_then(anchors_of).map_or(0, |a| a.0.len());
    if part.to > part.from {
        part.to - part.from - 1
    } else {
        (n + part.to - part.from).saturating_sub(1)
    }
}

/// A line's points with one part changed, and what to say of it.
fn changed_part(
    work: &Work,
    fit: &CurveFitState,
    anchors: &[Anchor],
    closed: bool,
    (from, to): (usize, usize),
    into: Become,
) -> Option<(Vec<Anchor>, String)> {
    let how = fit.how(work.doc.job.units == Units::Mm);
    let unit = work.doc.job.unit();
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
