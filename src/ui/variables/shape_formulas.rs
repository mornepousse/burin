//! The shapes whose sizes were typed as sums of variables, redrawn when a variable changes.

use crate::formula::{self};
use crate::i18n::tr;
use crate::ui::app::{DrawForm, DrawKind};

impl crate::ui::app::Doc {
    /// Fills the open form with the sums the shape it edits was typed with.
    pub(in crate::ui) fn formulas_into_form(&self, f: &mut crate::ui::app::DrawForm) {
        let Some(sf) = f.editing.and_then(|id| self.shape_formulas.get(&id)) else { return };
        f.formulas = sf.values.clone();
        if sf.values.contains_key("x") || sf.values.contains_key("y") {
            f.anchor = sf.anchor;
            f.relative = false;
        }
    }

    /// Works the shapes typed with sums out again with `context`: the shapes whose lines changed.
    /// Nothing changes when a sum can't be worked out; it says which shape.
    pub(super) fn refresh_shape_formulas(&mut self, context: &formula::Context) -> Result<Vec<u64>, String> {
        let mut changed = Vec::new();
        let mut updates: Vec<(u64, crate::ui::app::Prim)> = Vec::new();
        for (id, sf) in &self.shape_formulas {
            let Some(v) = self.vectors.iter().find(|v| v.id == *id) else { continue };
            if let Some(prim) = self.prim_with(v, sf, context)? {
                if prim != v.prim {
                    updates.push((*id, prim));
                }
            }
        }
        for (id, prim) in updates {
            if let Some(v) = self.vectors.iter_mut().find(|v| v.id == id) {
                v.paths = prim.paths();
                v.prim = prim;
                changed.push(id);
            }
        }
        // Shapes no longer there forget their sums.
        let ids: Vec<u64> = self.vectors.iter().map(|v| v.id).collect();
        self.shape_formulas.retain(|id, _| ids.contains(id));
        Ok(changed)
    }

    /// What shape `v` becomes with its sums `sf` worked out with `context`; None when it isn't a
    /// shape a form draws (any more).
    pub(in crate::ui) fn prim_with(
        &self,
        v: &crate::ui::app::Vector,
        sf: &crate::ui::app::ShapeFormulas,
        context: &formula::Context,
    ) -> Result<Option<crate::ui::app::Prim>, String> {
        let Some(kind) = DrawForm::kind_of(&v.prim) else { return Ok(None) };
        let mut f = DrawForm::new(kind, &self.job);
        if !f.load_shape(v) {
            return Ok(None);
        }
        let fail = |text: &str, e: formula::FormulaError| format!("{} ({}): {}", kind_label(kind), text, e.text());
        for (key, text) in sf.values.iter().filter(|(k, _)| !matches!(k.as_str(), "x" | "y")) {
            let value = formula::evaluate(text, context).map_err(|e| fail(text, e))?;
            f.set_field(key, value);
        }
        // Its place: the chosen point of its box, counted from the job's zero.
        if sf.values.contains_key("x") || sf.values.contains_key("y") {
            let zero = self.job.origin();
            let Some((lo, hi)) = f.prim().and_then(|p| crate::geom::bbox(&p.paths())) else { return Ok(None) };
            let a = crate::ui::drawing::edit::anchor_point(lo, hi, sf.anchor);
            let off = [a[0] - f.c[0], a[1] - f.c[1]];
            let mut at = [a[0] - zero[0], a[1] - zero[1]];
            for (axis, key) in ["x", "y"].iter().enumerate() {
                if let Some(text) = sf.values.get(*key) {
                    at[axis] = formula::evaluate(text, context).map_err(|e| fail(text, e))?;
                }
            }
            f.c = [at[0] + zero[0] - off[0], at[1] + zero[1] - off[1]];
        }
        Ok(f.prim())
    }
}

/// A shape's kind, as the forms name it.
fn kind_label(kind: crate::ui::app::DrawKind) -> &'static str {
    match kind {
        DrawKind::Circle => tr("Circle"),
        DrawKind::Ellipse => tr("Ellipse"),
        DrawKind::Rect => tr("Rectangle"),
        DrawKind::Polygon => tr("Polygon"),
        DrawKind::Star => tr("Star"),
        DrawKind::Polyline => tr("Lines"),
        DrawKind::Arc => tr("Arc"),
        DrawKind::Curve => tr("Curve"),
        DrawKind::Spiral => tr("Spiral"),
        DrawKind::Text => tr("Text"),
    }
}
