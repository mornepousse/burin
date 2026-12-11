//! What smoothing makes of the chosen shapes, shown first, then put in their place.

use super::state::Preview;
use super::CurveFitState;
use crate::project::shapes::Smoothing;
use crate::project::{Units, Vector};
use crate::ui::app::*;

impl CurveFitState {
    /// Works the preview out again if the shapes or the settings changed.
    pub(super) fn refresh_smoothing(&mut self, work: &Work) {
        let how = (self.how(work.doc.job.units == Units::Mm), self.join);
        let same = self.preview.as_ref().is_some_and(|p| {
            p.how == how
                && p.of.len() == work.chosen_vectors().count()
                && p.of.iter().zip(work.chosen_vectors()).all(|(a, v)| a.0 == v.id && a.1 == v.paths)
        });
        if !same {
            let of = work.chosen_vectors().map(|v| (v.id, v.paths.clone())).collect();
            self.preview = Some(Preview { how, of, result: self.smoothing(work) });
        }
    }

    /// What smoothing the chosen shapes would make, as the window's settings are now.
    pub(in crate::ui::drawing) fn smoothing(&self, work: &Work) -> Smoothing {
        let chosen: Vec<&Vector> = work.chosen_vectors().collect();
        Smoothing::of(&work.doc, &chosen, self.how(work.doc.job.units == Units::Mm), self.join)
    }

    /// Puts the smoothed shapes in the place of the chosen ones, or beside them.
    /// False when there is nothing to smooth.
    pub(super) fn put_smoothing(&mut self, work: &mut Work) -> bool {
        self.refresh_smoothing(work);
        let Some(Preview { result, .. }) = self.preview.take() else { return false };
        if result.shapes.is_empty() {
            return false;
        }
        work.checkpoint();
        if self.replace {
            for (from, shape) in result.shapes {
                let id = shape.id;
                work.doc.replace_shapes(&from, shape);
                work.selection.shapes.retain(|v| *v == id || !from.contains(v));
            }
        } else {
            work.selection.shapes = result
                .shapes
                .into_iter()
                .map(|(_, mut shape)| {
                    shape.each_mut(&mut |v| v.id = work.doc.new_id());
                    let id = shape.id;
                    work.doc.vectors.push(shape);
                    id
                })
                .collect();
        }
        work.selection.picked_nodes.clear();
        work.notices.status = tf!("Smoothed: {} points before, {} now.", result.before, result.after);
        true
    }
}
