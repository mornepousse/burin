//! Rounding a corner under a click: finding the corner, working out the fillet, showing it beforehand.

use crate::geom::{FilletKind, P};
use crate::project::constraints::hold_fillet;
use crate::project::shapes::FilletPlan;
use crate::ui::app::*;

impl App {
    /// Rounds the sharp corner nearest to `at`, within `reach`.
    pub(crate) fn fillet_at(&mut self, at: P, reach: f64, radius: f64, kind: FilletKind) -> bool {
        let done = self.keep_rules(|a| a.fillet_inner(at, reach, radius, kind));
        if let Some((id, start, end)) = self.drawing.rules.new_fillet.take() {
            hold_fillet(&mut self.work.doc, id, start, end);
        }
        done
    }

    fn fillet_inner(&mut self, at: P, reach: f64, radius: f64, kind: FilletKind) -> bool {
        let plan = match FilletPlan::at(&self.work.doc.vectors, self.work.doc.sight(), at, reach, radius, kind) {
            Ok(plan) => plan,
            Err(why) => {
                self.work.notices.status = why.into();
                return false;
            }
        };
        self.work.checkpoint();
        let (start, end) = (plan.start, plan.end);
        let id = plan.apply(&mut self.work.doc.vectors, &mut self.work.doc.fillets, kind, radius);
        if kind == FilletKind::Normal {
            self.drawing.rules.new_fillet = Some((id, start, end));
        }
        true
    }
}
