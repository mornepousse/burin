//! `ShapeFormulas`: the shapes whose sizes were typed as sums of variables, redrawn when a variable changes.

use super::{Datum, DrawForm, DrawKind, Prim, Vector};
use crate::base::formula::{self};
use crate::base::i18n::tr;
use crate::project::shapes::Shapes;
use crate::project::Job;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The sums one shape was typed with: by field ("w", "h", "r", "d", "x", "y"...), and the point of
/// its box X and Y place.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShapeFormulas {
    pub values: BTreeMap<String, String>,
    pub anchor: Datum,
}

impl ShapeFormulas {
    /// What shape `v` becomes with these sums worked out with `context`; None when it isn't a
    /// shape a form draws (any more).
    fn prim_of(&self, v: &Vector, job: &Job, context: &formula::Context) -> Result<Option<Prim>, String> {
        let Some(kind) = DrawForm::kind_of(v) else { return Ok(None) };
        let mut f = DrawForm::new(kind, job);
        if !f.load_shape(v) {
            return Ok(None);
        }
        let fail = |text: &str, e: formula::FormulaError| format!("{} ({}): {}", kind_label(kind), text, e.text());
        for (key, text) in self.values.iter().filter(|(k, _)| !matches!(k.as_str(), "x" | "y")) {
            let value = formula::evaluate(text, context).map_err(|e| fail(text, e))?;
            f.set_field(key, value);
        }
        // Its place: the chosen point of its box, counted from the job's zero.
        if self.values.contains_key("x") || self.values.contains_key("y") {
            let zero = job.origin();
            let Some((lo, hi)) = f.prim().and_then(|p| crate::geometry::geom::bbox(&p.paths())) else { return Ok(None) };
            let a = self.anchor.of_box(lo, hi);
            let off = [a[0] - f.c[0], a[1] - f.c[1]];
            let mut at = [a[0] - zero[0], a[1] - zero[1]];
            for (axis, key) in ["x", "y"].iter().enumerate() {
                if let Some(text) = self.values.get(*key) {
                    at[axis] = formula::evaluate(text, context).map_err(|e| fail(text, e))?;
                }
            }
            f.c = [at[0] + zero[0] - off[0], at[1] + zero[1] - off[1]];
        }
        Ok(f.prim())
    }
}

/// The sums shapes' sizes and places were typed as, by shape: changing a variable redraws the
/// shapes that use it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ShapeSums(BTreeMap<u64, ShapeFormulas>);

impl std::ops::Deref for ShapeSums {
    type Target = BTreeMap<u64, ShapeFormulas>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for ShapeSums {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl ShapeSums {
    /// Fills the open form with the sums the shape it edits was typed with.
    pub fn into_form(&self, f: &mut DrawForm) {
        let Some(sf) = f.editing.and_then(|id| self.get(&id)) else { return };
        f.formulas = sf.values.clone();
        if sf.values.contains_key("x") || sf.values.contains_key("y") {
            f.anchor = sf.anchor;
            f.relative = false;
        }
    }

    /// Works the shapes typed with sums out again with `context`: the shapes whose lines changed.
    /// Nothing changes when a sum can't be worked out; it says which shape.
    pub fn refresh(&mut self, shapes: &mut Shapes, job: &Job, context: &formula::Context) -> Result<Vec<u64>, String> {
        let mut changed = Vec::new();
        let mut there = std::collections::BTreeSet::new();
        let mut problem = None;
        for v in shapes.iter_mut() {
            let mut sums = false;
            v.each(&mut |m| {
                there.insert(m.id);
                sums |= self.contains_key(&m.id);
            });
            if sums {
                match self.work_out(v, job, context) {
                    Ok(true) => changed.push(v.id),
                    Ok(false) => {}
                    Err(why) => problem = Some(why),
                }
            }
        }
        if let Some(why) = problem {
            return Err(why);
        }
        // Shapes no longer there forget their sums.
        self.retain(|id, _| there.contains(id));
        Ok(changed)
    }

    /// Draws a shape again, and those in it when it's a group, with the sums they were typed with
    /// worked out with `context`. Whether that changed anything.
    pub(crate) fn work_out(&self, v: &mut Vector, job: &Job, context: &formula::Context) -> Result<bool, String> {
        v.settle_members();
        let mut changed = false;
        let mut problem = None;
        v.each_mut(&mut |m: &mut Vector| {
            let Some(sf) = self.get(&m.id) else { return };
            match sf.prim_of(m, job, context) {
                Ok(Some(prim)) if prim != m.prim => {
                    m.paths = prim.paths();
                    m.prim = prim;
                    changed = true;
                }
                Ok(_) => {}
                Err(why) => problem = Some(why),
            }
        });
        if changed {
            v.refresh_group_paths();
        }
        problem.map_or(Ok(changed), Err)
    }
}

/// A shape's kind, as the forms name it.
fn kind_label(kind: DrawKind) -> &'static str {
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
        DrawKind::Code => tr("Code"),
    }
}
