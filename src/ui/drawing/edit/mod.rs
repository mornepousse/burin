//! Shape editing behind the Drawing tab's forms: transforms, copies, fillets, trimming and more.

use crate::project::TurnedBox;
use crate::ui::app::*;
use crate::ui::drawing::edit::arranging::{blocks, selection_in_click_order};
use crate::ui::drawing::edit::copies::{array_copy, circular_copy, copy_along};
use crate::ui::drawing::edit::joining::join_with;
use crate::ui::drawing::edit::textures::make_wave_texture;
use crate::ui::drawing::selection_edit::offset_selected;
use crate::ui::drawing::turnedbox::turned_box;

pub(in crate::ui) mod arranging;
pub(in crate::ui) mod copies;
pub(in crate::ui) mod dimensions;
pub(in crate::ui) mod fillets;
pub(in crate::ui) mod joining;
pub(in crate::ui) mod text_to_curves;
pub(in crate::ui) mod textures;
pub(in crate::ui) mod trimming;
mod validating;

#[cfg(test)]
mod tests;

impl App {
    pub(crate) fn apply_xform(&mut self) {
        let LeftForm::Xform(f) = &self.drawing.left else { return };
        let f = f.clone();
        // A texture fills the material when nothing is chosen.
        if f.kind == Xform::WaveTexture {
            make_wave_texture(&mut self.work, &f);
            return;
        }
        let Some((lo, hi)) = self.work.selected_bbox() else {
            self.work.notices.status = crate::i18n::tr("Select one or more shapes first.").into();
            return;
        };
        let at = f.anchor.of_box(lo, hi);
        match f.kind {
            Xform::Move => {
                self.work.checkpoint();
                let (dx, dy) = if f.absolute { (f.dx - at[0], f.dy - at[1]) } else { (f.dx, f.dy) };
                self.work.translate_selected(dx, dy);
            }
            Xform::Scale if f.each => scale_each(&mut self.work, &f),
            Xform::Rotate if f.each => rotate_each(&mut self.work, &f),
            Xform::Scale => scale_together(&mut self.work, &f),
            Xform::Rotate => rotate_together(&mut self.work, &f),
            Xform::Offset => offset_selected(&mut self.work, f.distance, f.outward, f.sharp_corners),
            Xform::BlockCopy => array_copy(&mut self.work, &mut self.drawing.rules, &f, lo, hi),
            Xform::CircularCopy => circular_copy(&mut self.work, &mut self.drawing.rules, &f),
            Xform::CopyAlong => copy_along(&mut self.work, &f),
            Xform::Join => join_with(&mut self.work, &mut self.drawing.rules, f.distance),
            Xform::Nest => self.nest_selected(&f),
            Xform::TextOnCurve => self.set_text_on_curve(&f),
            Xform::WaveTexture => make_wave_texture(&mut self.work, &f),
            _ => {}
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
        let keep = std::mem::replace(&mut work.selection.shapes, block.ids);
        work.map_selected(|p| {
            let (x, y) = (p[0] - c[0], p[1] - c[1]);
            [c[0] + x * k - y * s, c[1] + x * s + y * k]
        });
        work.selection.shapes = keep;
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
}
