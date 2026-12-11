//! Rounding a corner under a click: finding the corner, working out the fillet, showing it beforehand.

use crate::geom::{FilletKind, P};
use crate::project::constraints::hold_fillet;
use crate::project::shapes::FilletPlan;
use crate::ui::app::*;
use crate::ui::drawing::constraints::RulesState;

/// Rounds the sharp corner nearest to `at`, within `reach`.
pub(in crate::ui) fn fillet_at(work: &mut Work, rules: &mut RulesState, at: P, reach: f64, radius: f64, kind: FilletKind) -> bool {
    let made = rules.keep(work, |work| fillet(work, at, reach, radius, kind));
    if let Some((id, start, end)) = made.filter(|_| kind == FilletKind::Normal) {
        hold_fillet(&mut work.doc, id, start, end);
    }
    made.is_some()
}

/// Rounds the corner nearest to `at`: the shape it is of, and the ends of what was drawn there. None
/// when there is no corner.
fn fillet(work: &mut Work, at: P, reach: f64, radius: f64, kind: FilletKind) -> Option<(u64, P, P)> {
    let plan = match FilletPlan::at(&work.doc.vectors, work.doc.sight(), at, reach, radius, kind) {
        Ok(plan) => plan,
        Err(why) => {
            work.notices.status = why.into();
            return None;
        }
    };
    work.checkpoint();
    let (start, end) = (plan.start, plan.end);
    let id = plan.apply(&mut work.doc.vectors, &mut work.doc.fillets, kind, radius);
    Some((id, start, end))
}
