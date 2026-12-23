//! Shape editing behind the Drawing tab's forms: transforms, copies, fillets, trimming and more.

use super::curvetextform::set_text_on_curve;
use super::selection_edit::{offset_selected, OffsetSides};
use super::turnedbox::turned_box;
use crate::project::TurnedBox;
use crate::ui::app::*;
use arranging::{blocks, selection_in_click_order};
use copies::{array_copy, circular_copy, copy_along};
use joining::join_with;
use textures::make_wave_texture;

pub(in crate::ui) mod arranging;
pub(in crate::ui) mod copies;
pub(in crate::ui) mod dimensions;
pub(in crate::ui) mod drawing_check;
pub(in crate::ui) mod fillets;
pub(in crate::ui) mod joining;
pub(in crate::ui) mod text_to_curves;
pub(in crate::ui) mod textures;
pub(in crate::ui) mod trimming;

#[cfg(test)]
mod tests;

impl DrawingBoard {
    pub(in crate::ui) fn apply_xform(&mut self, work: &mut Work, model3d: &mut Model3d) {
        let LeftForm::Xform(f) = &self.in_hand.form else { return };
        let f = f.clone();
        // A texture fills the material when nothing is chosen.
        if f.kind == Xform::WaveTexture {
            make_wave_texture(work, &f);
            return;
        }
        let Some((lo, hi)) = work.selected_bbox() else {
            work.notices.status = crate::i18n::tr("Select one or more shapes first.").into();
            return;
        };
        let at = f.anchor.of_box(lo, hi);
        match f.kind {
            Xform::Move => {
                work.checkpoint();
                let (dx, dy) = if f.absolute { (f.dx - at[0], f.dy - at[1]) } else { (f.dx, f.dy) };
                work.translate_selected(dx, dy);
            }
            Xform::Scale if f.each => scale_each(work, &f),
            Xform::Rotate if f.each => rotate_each(work, &f),
            Xform::Scale => scale_together(work, &f),
            Xform::Rotate => rotate_together(work, &f),
            Xform::Offset => offset_selected(work, f.distance, OffsetSides::from_form(&f), f.sharp_corners, f.drop_original),
            Xform::BlockCopy => array_copy(work, &mut self.rules, &f, lo, hi),
            Xform::CircularCopy => circular_copy(work, &mut self.rules, &f),
            Xform::CopyAlong => copy_along(work, &f),
            Xform::Join => join_with(work, &mut self.rules, f.distance),
            Xform::Nest => self.nest_selected(work, model3d, &f),
            Xform::TextOnCurve => set_text_on_curve(work, &f),
            Xform::WaveTexture => make_wave_texture(work, &f),
            _ => {}
        }
        if f.kind == Xform::Scale {
            self.size_form_at_new_size();
        }
    }

    /// Once the size is given, the form shows the shapes as they now are, at 100 %: its boxes show the
    /// size just given, and applying again changes nothing rather than growing them once more.
    fn size_form_at_new_size(&mut self) {
        if let LeftForm::Xform(form) = &mut self.in_hand.form {
            (form.sx, form.sy) = (100.0, 100.0);
        }
    }
}

/// The box a form works in: turned like the chosen shapes, unless the form says not to.
pub(super) fn box_for(work: &Work, f: &XformForm) -> Option<TurnedBox> {
    if f.own_box {
        turned_box(work)
    } else {
        work.selected_bbox().map(|(lo, hi)| TurnedBox { angle: 0.0, lo, hi })
    }
}

/// Resizes each chosen shape on its own, held by the form's point of its own box.
fn scale_each(work: &mut Work, f: &XformForm) {
    work.checkpoint();
    let (sx, sy) = (f.sx / 100.0, if f.keep_ratio { f.sx } else { f.sy } / 100.0);
    for id in work.selection.shapes.clone() {
        let keep = std::mem::replace(&mut work.selection.shapes, vec![id]);
        if let Some(b) = box_for(work, f) {
            let own = f.anchor.of_box(b.lo, b.hi);
            work.map_selected(b.along(|p| [own[0] + (p[0] - own[0]) * sx, own[1] + (p[1] - own[1]) * sy]));
        }
        work.selection.shapes = keep;
    }
}

/// Turns each chosen shape (a whole piece as one) about the form's point of its own box.
fn rotate_each(work: &mut Work, f: &XformForm) {
    work.checkpoint();
    let (s, k) = f.angle.to_radians().sin_cos();
    let items = selection_in_click_order(work);
    for block in blocks(work, &items, None) {
        let c = f.anchor.of_box(block.lo, block.hi);
        let turned = block.ids.clone();
        let keep = std::mem::replace(&mut work.selection.shapes, block.ids);
        work.map_selected(|p| {
            let (x, y) = (p[0] - c[0], p[1] - c[1]);
            [c[0] + x * k - y * s, c[1] + x * s + y * k]
        });
        work.selection.shapes = keep;
        work.turn_rules_of(&turned, f.angle);
    }
}

/// Resizes the chosen shapes together, held by the form's point of the box around them.
fn scale_together(work: &mut Work, f: &XformForm) {
    work.checkpoint();
    let (sx, sy) = (f.sx / 100.0, if f.keep_ratio { f.sx } else { f.sy } / 100.0);
    if let Some(b) = box_for(work, f) {
        let at = f.anchor.of_box(b.lo, b.hi);
        work.map_selected(b.along(|p| [at[0] + (p[0] - at[0]) * sx, at[1] + (p[1] - at[1]) * sy]));
    }
}

/// Turns the chosen shapes together about the form's pivot.
fn rotate_together(work: &mut Work, f: &XformForm) {
    work.checkpoint();
    let (s, k) = f.angle.to_radians().sin_cos();
    let c = f.pivot;
    work.map_moving(|p| {
        let (x, y) = (p[0] - c[0], p[1] - c[1]);
        [c[0] + x * k - y * s, c[1] + x * s + y * k]
    });
    let turned = work.moving_ids();
    work.turn_rules_of(&turned, f.angle);
}
