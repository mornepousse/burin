//! Distort: bending shapes inside an envelope.
//!
//! A component can be distorted the same way (Model > Distort Selected Component opens this
//! form): with one component selected and, for an envelope on curves, the curves as the only
//! vectors, its heights follow the envelope, in one step to undo ("Envelope Distort Component").

use super::turnedbox::box_turned;
use super::types::{Drag, EnvelopeKind};
use crate::geom::{self, P};
use crate::project::shapes::Envelope;
use crate::ui::app::*;
use crate::ui::drawing::canvas::{PointerNow, View2dState};
use crate::ui::drawing::constraints::RulesState;

#[cfg(test)]
mod tests;

/// The Distort Selected Component command.
pub(crate) const DISTORT_COMPONENT_COMMAND: u32 = 33265;

/// The shape a selection is being bent into, while the form is open.
#[derive(Default)]
pub(in crate::ui) struct DistortState {
    pub envelope: Option<Envelope>,
}

impl DistortState {
    /// Puts the selection into an envelope; a turned shape into its `own_box`, when that is wanted.
    pub(in crate::ui) fn apply_envelope(&mut self, work: &mut Work, rules: &mut RulesState, kind: EnvelopeKind, own_box: bool) -> bool {
        let (objects, curves) = match envelope_parts(work, kind) {
            Ok(parts) => parts,
            Err(why) => {
                work.notices.status = why;
                return false;
            }
        };
        let component =
            if objects.is_empty() { work.selection.component.map(|i| (i, work.doc.model().component_heights(i))) } else { None };
        let bounds = match &component {
            Some((_, g)) => g.raised_box(),
            None => geom::bbox(work.doc.vectors.iter().filter(|v| objects.contains(&v.id())).flat_map(|v| v.paths.iter())),
        };
        let Some((lo, hi)) = bounds else { return false };
        let shapes = &work.doc.vectors;
        let (curves, orig) = (Envelope::between(shapes, &curves, lo, hi), Envelope::ready_to_bend(shapes, &objects, lo, hi));
        // Round turned shapes, their own box.
        let straight = crate::project::TurnedBox { angle: 0.0, lo, hi };
        let own = own_box && kind == EnvelopeKind::BoundingBox && component.is_none();
        let round = box_turned(work).filter(|_| own).unwrap_or(straight);
        let (lo, hi, corners) = (round.lo, round.hi, round.corners());
        let envelope = Envelope { orig, lo, hi, corners, curves, angle: round.angle, component };
        self.envelope = Some(envelope.clone());
        rules.keep(work, |work| {
            work.checkpoint();
            envelope.bend(&mut work.doc.vectors);
        });
        bend_component(work, &envelope);
        work.selection.shapes = objects;
        work.notices.status = crate::i18n::tr("Distortion applied.").into();
        true
    }

    /// The handles only exist while the Distort form is open.
    pub(in crate::ui) fn drop_stale_envelope(&mut self, form: &LeftForm) {
        if self.envelope.is_some() && !matches!(form, LeftForm::Xform(f) if f.kind == Xform::Distort) {
            self.envelope = None;
        }
    }

    /// The corners of the envelope are dragged.
    pub(in crate::ui::drawing) fn handle_distort(&mut self, work: &mut Work, view2d: &mut View2dState, now: &PointerNow) {
        if let Some(p) = now.press {
            let Some(corners) = self.envelope.as_ref().map(|e| e.corners) else { return };
            let hit = (0..4).find(|i| (view2d.camera.to_screen(corners[*i]) - p).length() < 10.0);
            if let Some(i) = hit {
                view2d.drag = Drag::Envelope(i);
            }
        }
        if let (Drag::Envelope(i), Some(p)) = (&view2d.drag, now.pointer) {
            let (i, to) = (*i, view2d.snapped(work, view2d.camera.to_world(p)));
            self.move_envelope_corner(work, i, to);
        }
        if now.response.drag_stopped() {
            view2d.drag = Drag::None;
        }
    }

    /// Moves one corner of the envelope.
    pub(in crate::ui) fn move_envelope_corner(&mut self, work: &mut Work, corner: usize, to: P) {
        if let Some(env) = &mut self.envelope {
            env.corners[corner] = to;
        }
        let Some(env) = self.envelope.clone() else { return };
        bend_component(work, &env);
        env.bend(&mut work.doc.vectors);
    }

    /// Finishes: the shapes keep their new form and the handles go away.
    pub(in crate::ui) fn bake_envelope(&mut self) {
        self.envelope = None;
    }
}

/// Bends the component being distorted, when there is one.
fn bend_component(work: &mut Work, env: &Envelope) {
    let Some((i, before)) = &env.component else { return };
    let warped = env.warp(before);
    if *i < work.doc.components.len() && crate::ui::model::modeltools::surface_from(&warped).is_some() {
        crate::ui::model::modeltools::replace_heights(work, *i, &warped);
        work.selection.component = Some(*i);
    }
}

/// Which shapes are distorted and which are the curves, in the order they were clicked.
fn envelope_parts(work: &Work, kind: EnvelopeKind) -> Result<(Vec<u64>, Vec<u64>), String> {
    let order: Vec<u64> = work.selection.shapes.iter().copied().filter(|id| work.doc.vectors.iter().any(|v| v.id() == *id)).collect();
    let curves_wanted = match kind {
        EnvelopeKind::BoundingBox => 0,
        EnvelopeKind::OneCurve => 1,
        EnvelopeKind::TwoCurves => 2,
    };
    // A selected component with only the curves chosen: the component is what bends.
    let component = work.selection.component.filter(|i| *i < work.doc.components.len());
    if order.len() == curves_wanted && component.is_some() {
        for id in &order {
            let Some(v) = work.doc.vectors.iter().find(|v| v.id() == *id) else { continue };
            if v.paths.len() != 1 || v.paths[0].closed || v.paths[0].pts.len() < 2 {
                return Err(crate::i18n::tr("The last selected shapes must be open lines.").to_string());
            }
        }
        if component.is_some_and(|i| !work.doc.components[i].visible) {
            return Err(
                crate::i18n::tr("The selected component is not visible. To work with a selected component it must be visible.").to_string()
            );
        }
        return Ok((Vec::new(), order));
    }
    if order.len() <= curves_wanted {
        return Err(match curves_wanted {
            0 => crate::i18n::tr("Select the object to distort.").to_string(),
            1 => crate::i18n::tr("Select the object, then one open line under it.").to_string(),
            _ => crate::i18n::tr("Select the object, then two open lines.").to_string(),
        });
    }
    let (objects, curves) = order.split_at(order.len() - curves_wanted);
    for id in curves {
        let Some(v) = work.doc.vectors.iter().find(|v| v.id() == *id) else { continue };
        if v.paths.len() != 1 || v.paths[0].closed || v.paths[0].pts.len() < 2 {
            return Err(crate::i18n::tr("The last selected shapes must be open lines.").to_string());
        }
    }
    Ok((objects.to_vec(), curves.to_vec()))
}

/// Says whether the selection suits the chosen envelope.
pub(in crate::ui) fn envelope_check(work: &Work, kind: EnvelopeKind) -> Result<(), String> {
    envelope_parts(work, kind).map(|_| ())
}
