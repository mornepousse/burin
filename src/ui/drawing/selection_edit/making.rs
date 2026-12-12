//! Making shapes from the open form: a drawn shape, a line, a 3D shape.

use crate::geom::Path;
use crate::model3d::relief::Component;
use crate::project::{DrawKind, Prim, ShapeFormulas};
use crate::ui::app::*;
use crate::ui::drawing::codes::CodesState;

impl DrawingBoard {
    pub(in crate::ui) fn apply_draw(&mut self, work: &mut Work, codes: &mut CodesState) {
        let LeftForm::Draw(form) = &self.in_hand.form else { return };
        let form = form.clone();
        if matches!(form.kind, DrawKind::Polyline | DrawKind::Curve) {
            self.in_hand.finish_line(work, false);
            return;
        }
        let Some(prim) = form.prim() else { return };
        let paths = prim.paths();
        if paths.is_empty() {
            let why = if form.kind == DrawKind::Code { form.code.shapes().err().map(|e| e.text()) } else { None };
            work.notices.status = why.unwrap_or_else(|| crate::i18n::tr("Type some text first.").into());
            return;
        }
        work.checkpoint();
        let existing = form.editing.filter(|id| work.doc.vectors.iter().any(|v| v.id() == *id));
        let id = match existing.and_then(|id| work.doc.vectors.iter_mut().find(|v| v.id() == id)) {
            Some(v) => {
                v.paths.clone_from(&paths);
                v.set_prim(prim);
                v.id()
            }
            None => work.doc.add_vector(paths.clone(), prim),
        };
        // The sums it was typed with stay with it, so a variable changed later redraws it.
        let sums: std::collections::BTreeMap<String, String> =
            form.formulas.iter().filter(|(_, v)| !v.trim().is_empty()).map(|(k, v)| (k.clone(), v.clone())).collect();
        if sums.is_empty() {
            work.doc.shape_formulas.remove(&id);
        } else {
            work.doc.shape_formulas.insert(id, ShapeFormulas { values: sums, anchor: form.anchor });
        }
        work.selection.shapes = vec![id];
        if form.kind == DrawKind::Code {
            codes.note_used(form.code.kind);
        }
        if let (LeftForm::Draw(f), Some(v)) = (&mut self.in_hand.form, work.doc.vectors.iter().find(|v| v.id() == id)) {
            (f.editing, f.loaded) = (Some(id), Box::new(v.prim().clone()));
        }
        if existing.is_none() {
            return;
        }
        // A rule on the shape has the last word; say so rather than quietly undoing the typing.
        let ruled = work.doc.constraints.iter().any(|c| c.items.iter().any(|e| e.vector() == id));
        if ruled {
            self.rules.maintain_constraints(work, &self.view2d);
        }
        let now = work.doc.vectors.iter().find(|v| v.id() == id).cloned();
        if let Some(v) = now.filter(|v| ruled && v.paths != paths) {
            if let LeftForm::Draw(f) = &mut self.in_hand.form {
                f.load_shape(&v);
            }
            work.notices.status =
                crate::i18n::tr("A rule on this shape kept its size. Change the rule's dimension, or remove the rule.").into();
        }
    }
}

impl ToolInHand {
    /// Turns the clicked points of the line tools into a shape.
    pub(in crate::ui) fn finish_line(&mut self, work: &mut Work, close: bool) {
        let LeftForm::Draw(form) = &mut self.form else { return };
        let pts = std::mem::take(&mut form.points);
        let curve = form.kind == DrawKind::Curve;
        let bent = self.line_tool.bent_line(&pts).filter(|_| !curve);
        self.line_tool.bends.clear();
        self.line_tool.pulling = false;
        if pts.len() < 2 {
            return;
        }
        work.checkpoint();
        let id = if let Some(anchors) = bent {
            let prim = Prim::Bezier { anchors, closed: close };
            work.doc.add_vector(prim.paths(), prim)
        } else if curve {
            // A curve keeps its clicked points as anchors with handles, for the node tool.
            let prim = Prim::Bezier { anchors: crate::bezier::through(&pts, close), closed: close };
            work.doc.add_vector(prim.paths(), prim)
        } else {
            work.doc.add_vector(vec![Path { pts, closed: close }], Prim::Free)
        };
        work.selection.shapes = vec![id];
    }
}

impl Model3d {
    pub(in crate::ui) fn add_component(&mut self, work: &mut Work, layout: &mut WindowLayout, form: ShapeForm) {
        if let Some(i) = form.editing.filter(|i| *i < work.doc.components.len()) {
            work.checkpoint();
            let c = &mut work.doc.components[i];
            form.give(c);
        } else {
            let cut = work.doc.vectors.cut_ids(&work.selection.shapes);
            let paths: Vec<Path> = work
                .doc
                .vectors
                .iter()
                .filter(|v| cut.contains(&v.id()))
                .flat_map(|v| v.paths.iter().cloned())
                .filter(|p| p.closed)
                .collect();
            if paths.is_empty() {
                work.notices.status = crate::i18n::tr("Select a closed shape in the 2D view first.").into();
                return;
            }
            work.checkpoint();
            let n = work.doc.components.len() + 1;
            work.doc.components.push(Component {
                name: tf!("Shape {n}"),
                paths,
                profile: form.profile,
                height: form.height,
                base: form.base,
                combine: form.combine,
                visible: true,
                surface: None,
                whole: false,
                shaping: form.shaping.boxed(),
                ..Default::default()
            });
            work.selection.component = Some(n - 1);
        }
        work.model_dirty = true;
        self.view.carve.sim = None;
        layout.view3d = true;
    }
}
