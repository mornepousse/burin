//! What the rest of the program still asks of `App` about the rules, pictures, guides, measuring and
//! the forms of the drawing, passed on to what does it.

use super::*;

impl App {
    pub(in crate::ui) fn add_constraint(&mut self, kind: crate::project::constraints::Kind, items: Vec<crate::project::Elem>) -> bool {
        self.drawing.rules.add_constraint(&mut self.work, kind, items)
    }

    pub(in crate::ui) fn remove_rule(&mut self, i: usize) {
        self.drawing.rules.remove_rule(&mut self.work, i)
    }

    pub(in crate::ui) fn make_dimension(&mut self, picks: &[crate::project::Elem], mode: crate::project::constraints::DimMode) -> bool {
        self.drawing.rules.make_dimension(&mut self.work, &mut self.drawing.dim, picks, mode)
    }

    #[cfg(test)]
    pub(in crate::ui) fn open_dimension(&mut self, i: usize) {
        self.drawing.dim.open_dimension(&self.work, i)
    }

    pub(in crate::ui) fn set_dimension(&mut self, i: usize, value: f64) -> bool {
        self.drawing.set_dimension(&mut self.work, i, value)
    }

    pub(in crate::ui) fn refresh_dimension_formulas(&mut self, context: &crate::formula::Context) -> Result<usize, String> {
        self.drawing.dim.refresh_dimension_formulas(&mut self.work, &self.drawing.view2d, context)
    }

    #[cfg(test)]
    pub(in crate::ui) fn dim_parts(
        &self,
        c: &crate::project::constraints::Constraint,
    ) -> Option<crate::ui::drawing::constraints::dim_parts::DimParts> {
        self.drawing.view2d.dim_parts(&self.work.doc, c)
    }

    pub(in crate::ui) fn dim_at(&self, at: egui::Pos2) -> Option<usize> {
        self.drawing.rules.dim_at(&self.work.doc, &self.drawing.view2d, at)
    }

    #[cfg(test)]
    pub(in crate::ui) fn set_construction(&mut self, on: bool) {
        self.drawing.rules.set_construction(&mut self.work, on)
    }

    pub(in crate::ui) fn maintain_constraints(&mut self) {
        self.drawing.maintain_constraints(&mut self.work)
    }

    #[cfg(test)]
    pub(in crate::ui) fn rule_chips(&self) -> Vec<(usize, egui::Rect)> {
        self.drawing.view2d.rule_chips(&self.work.doc)
    }

    #[cfg(test)]
    pub(in crate::ui) fn sketch_click(&mut self, f: &XformForm, at: crate::geom::P, reach: f64) {
        self.drawing.rules.sketch_click(&mut self.work, &mut self.drawing.dim, f, at, reach)
    }

    #[cfg(test)]
    pub(in crate::ui) fn pick_for_constraint(&mut self, kind: crate::project::constraints::Kind, at: crate::geom::P, reach: f64) {
        self.drawing.rules.pick_for_constraint(&mut self.work, &mut self.drawing.dim, kind, at, reach)
    }

    pub(in crate::ui) fn definition_text(&self) -> Option<(String, egui::Color32)> {
        self.drawing.rules.definition_text(&self.work.doc)
    }

    pub(in crate::ui) fn rules_window(&mut self, ctx: &egui::Context) {
        self.drawing.rules_window(&mut self.work, &self.layout, ctx)
    }
}
