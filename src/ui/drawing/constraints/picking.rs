//! Clicks on the sheet while the sketch form is open: which element is under the pointer, and what the click does.

use super::{DimEdit, RulesState};
use crate::geom::P;
use crate::project::constraints::{element_at, Kind, Want};
use crate::ui::app::*;

impl DrawingBoard {
    /// Opens the form of the rules, with nothing picked yet.
    pub(in crate::ui) fn start_constraint_form(&mut self, work: &Work, layout: &mut WindowLayout) {
        self.rules.picks.clear();
        self.start_xform(work, layout, Xform::Constraints);
    }
}

impl DrawingBoard {
    /// Opens the sketch form with one tool ready.
    pub(in crate::ui::drawing) fn start_sketch_tool(&mut self, work: &Work, layout: &mut WindowLayout, kind: Option<Kind>, smart: bool) {
        self.start_constraint_form(work, layout);
        if let LeftForm::Xform(f) = &mut self.left {
            f.constraint = kind;
            f.smart = smart;
        }
    }
}

impl RulesState {
    /// What a click on the sheet does while the sketch form is open.
    pub(in crate::ui) fn sketch_click(&mut self, work: &mut Work, dim: &mut DimEdit, f: &XformForm, at: P, reach: f64) {
        if f.smart {
            let hit = element_at(&work.doc, at, reach, Want::Any);
            match hit {
                Some(e) if !self.picks.contains(&e) => {
                    self.picks.push(e);
                    if self.picks.len() == 2 {
                        let picks = std::mem::take(&mut self.picks);
                        self.make_dimension(work, dim, &picks, f.dim_mode);
                    }
                }
                Some(_) => {}
                None if self.picks.len() == 1 => {
                    // A click on empty sheet settles for the one thing picked.
                    let picks = std::mem::take(&mut self.picks);
                    self.make_dimension(work, dim, &picks, f.dim_mode);
                }
                None => work.notices.status = crate::i18n::tr("Click a line, a circle, or two points to dimension them.").into(),
            }
        } else if let Some(kind) = f.constraint {
            self.pick_for_constraint(work, dim, kind, at, reach);
        } else {
            match element_at(&work.doc, at, reach, Want::Any) {
                Some(e) => {
                    if let Some(i) = self.picks.iter().position(|p| *p == e) {
                        self.picks.remove(i);
                    } else {
                        self.picks.push(e);
                    }
                }
                None => self.picks.clear(),
            }
        }
    }

    /// Records a click for the rule being made, and adds the rule once it has what it needs.
    pub(in crate::ui) fn pick_for_constraint(&mut self, work: &mut Work, dim: &mut DimEdit, kind: Kind, at: P, reach: f64) {
        let Some(want) = kind.want(&self.picks) else { return };
        let Some(e) = element_at(&work.doc, at, reach, want) else {
            work.notices.status = kind.prompt().into();
            return;
        };
        if self.picks.contains(&e) {
            return;
        }
        self.picks.push(e);
        if kind.want(&self.picks).is_none() {
            let items = std::mem::take(&mut self.picks);
            // An angle is a value: its box opens to type it.
            if self.add_constraint(work, kind, items) && kind.has_value() {
                let i = work.doc.constraints.len() - 1;
                dim.open_dimension(work, i);
                dim.just_made = true;
            }
        }
    }
}
