//! Part of a line, between picked points, made an arc or smoothed; the rest of it stays as it was.

use crate::bezier::Anchor;
use crate::cam::toolpath::trim;
use crate::geom::P;
use crate::i18n::tr;
use crate::project::shapes::points::{Part, PartsChanged};
use crate::project::Units;
use crate::ui::app::*;
use crate::ui::drawing::curvefit::CurveFitState;
use crate::ui::icons::Icon;

/// What the part of a line between picked points can become.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Become {
    Arc,
    Smooth,
}

impl DrawingBoard {
    /// Makes the parts of lines between the picked points arcs, or smooths them.
    pub(in crate::ui) fn change_parts(&self, work: &mut Work, fit: &CurveFitState, into: Become) {
        let parts: Vec<Part> = self.tool.picked_parts(work).into_iter().filter(|p| p.points_inside(&work.doc.vectors) > 0).collect();
        if parts.is_empty() {
            work.notices.status =
                tr("With the point tool, pick the two ends of the part first: click one, then the other with Shift.").into();
            return;
        }
        let changed =
            PartsChanged::of(&work.doc.vectors, parts, |anchors, closed, part| changed_part(work, fit, anchors, closed, part, into));
        let Some(said) = changed.said else {
            work.notices.status = tr("These points are in a straight line: they make no arc.").into();
            return;
        };
        work.checkpoint();
        work.doc.redraw_lines(changed.lines);
        work.selection.picked_nodes.clear();
        work.notices.status = said;
    }
}

impl Tool2 {
    /// Whether the picked points mark a part of a line with points between its ends.
    pub(in crate::ui) fn can_change_part(self, work: &Work) -> bool {
        self.picked_parts(work).iter().any(|p| p.points_inside(&work.doc.vectors) > 0)
    }

    /// The lines of those parts.
    pub(in crate::ui::drawing) fn picked_part_lines(self, work: &Work) -> Vec<Vec<P>> {
        let shapes = &work.doc.vectors;
        self.picked_parts(work).into_iter().filter(|p| p.points_inside(shapes) > 0).filter_map(|p| p.line(shapes)).collect()
    }
}

/// What a part can become, with the pictures and names.
pub(crate) fn becomes() -> [(Become, Icon, &'static str); 2] {
    [(Become::Arc, Icon::Arc, tr("Turn this part into an arc")), (Become::Smooth, Icon::Smooth, tr("Smooth this part"))]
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
