//! Clicks on the sheet while the sketch form is open: which element is under the pointer, and what the click does.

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

impl App {
    /// Opens the sketch form with one tool ready.
    pub(in crate::ui::drawing) fn start_sketch_tool(&mut self, kind: Option<Kind>, smart: bool) {
        self.drawing.start_constraint_form(&self.work, &mut self.layout);
        if let LeftForm::Xform(f) = &mut self.drawing.left {
            f.constraint = kind;
            f.smart = smart;
        }
    }

    /// What a click on the sheet does while the sketch form is open.
    pub(in crate::ui::drawing) fn sketch_click(&mut self, f: &XformForm, at: P, reach: f64) {
        if f.smart {
            let hit = element_at(&self.work.doc, at, reach, Want::Any);
            match hit {
                Some(e) if !self.drawing.rules.picks.contains(&e) => {
                    self.drawing.rules.picks.push(e);
                    if self.drawing.rules.picks.len() == 2 {
                        let picks = std::mem::take(&mut self.drawing.rules.picks);
                        self.make_dimension(&picks, f.dim_mode);
                    }
                }
                Some(_) => {}
                None if self.drawing.rules.picks.len() == 1 => {
                    // A click on empty sheet settles for the one thing picked.
                    let picks = std::mem::take(&mut self.drawing.rules.picks);
                    self.make_dimension(&picks, f.dim_mode);
                }
                None => self.work.notices.status = crate::i18n::tr("Click a line, a circle, or two points to dimension them.").into(),
            }
        } else if let Some(kind) = f.constraint {
            self.pick_for_constraint(kind, at, reach);
        } else {
            match element_at(&self.work.doc, at, reach, Want::Any) {
                Some(e) => {
                    if let Some(i) = self.drawing.rules.picks.iter().position(|p| *p == e) {
                        self.drawing.rules.picks.remove(i);
                    } else {
                        self.drawing.rules.picks.push(e);
                    }
                }
                None => self.drawing.rules.picks.clear(),
            }
        }
    }

    /// Records a click for the rule being made, and adds the rule once it has what it needs.
    pub(super) fn pick_for_constraint(&mut self, kind: Kind, at: P, reach: f64) {
        let Some(want) = kind.want(&self.drawing.rules.picks) else { return };
        let Some(e) = element_at(&self.work.doc, at, reach, want) else {
            self.work.notices.status = kind.prompt().into();
            return;
        };
        if self.drawing.rules.picks.contains(&e) {
            return;
        }
        self.drawing.rules.picks.push(e);
        if kind.want(&self.drawing.rules.picks).is_none() {
            let items = std::mem::take(&mut self.drawing.rules.picks);
            // An angle is a value: its box opens to type it.
            if self.add_constraint(kind, items) && kind.has_value() {
                let i = self.work.doc.constraints.len() - 1;
                self.open_dimension(i);
                self.drawing.dim.just_made = true;
            }
        }
    }
}
