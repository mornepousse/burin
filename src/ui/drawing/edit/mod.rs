//! Shape editing behind the Drawing tab's forms: transforms, copies, fillets, trimming and more.

use crate::project::TurnedBox;
use crate::ui::app::*;

mod arranging;
mod copies;
mod dimensions;
mod fillets;
mod joining;
mod text_to_curves;
mod textures;
mod trimming;
mod validating;

#[cfg(test)]
mod tests;

impl App {
    /// The box a form works in: turned like the chosen shapes, unless the form says not to.
    pub(super) fn box_for(&self, f: &XformForm) -> Option<TurnedBox> {
        if f.own_box {
            self.turned_box()
        } else {
            self.work.selected_bbox().map(|(lo, hi)| TurnedBox { angle: 0.0, lo, hi })
        }
    }

    pub(crate) fn apply_xform(&mut self) {
        let LeftForm::Xform(f) = &self.drawing.left else { return };
        let f = f.clone();
        // A texture fills the material when nothing is chosen.
        if f.kind == Xform::WaveTexture {
            self.make_wave_texture(&f);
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
            Xform::Scale if f.each => self.scale_each(&f),
            Xform::Rotate if f.each => self.rotate_each(&f),
            Xform::Scale => self.scale_together(&f),
            Xform::Rotate => self.rotate_together(&f),
            Xform::Offset => self.offset_selected(f.distance, f.outward, f.sharp_corners),
            Xform::BlockCopy => self.array_copy(&f, lo, hi),
            Xform::CircularCopy => self.circular_copy(&f),
            Xform::CopyAlong => self.copy_along(&f),
            Xform::Join => self.join_with(f.distance),
            Xform::Nest => self.nest_selected(&f),
            Xform::TextOnCurve => self.set_text_on_curve(&f),
            Xform::WaveTexture => self.make_wave_texture(&f),
            _ => {}
        }
    }

    /// Resizes each chosen shape on its own, held by the form's point of its own box.
    fn scale_each(&mut self, f: &XformForm) {
        self.work.checkpoint();
        let (sx, sy) = (f.sx / 100.0, if f.keep_ratio { f.sx } else { f.sy } / 100.0);
        for id in self.work.selection.shapes.clone() {
            let keep = std::mem::replace(&mut self.work.selection.shapes, vec![id]);
            if let Some(b) = self.box_for(f) {
                let own = f.anchor.of_box(b.lo, b.hi);
                self.work.map_selected(b.along(|p| [own[0] + (p[0] - own[0]) * sx, own[1] + (p[1] - own[1]) * sy]));
            }
            self.work.selection.shapes = keep;
        }
    }

    /// Turns each chosen shape (a whole piece as one) about the form's point of its own box.
    fn rotate_each(&mut self, f: &XformForm) {
        self.work.checkpoint();
        let (s, k) = f.angle.to_radians().sin_cos();
        let items = self.selection_in_click_order();
        for block in self.blocks(&items, None) {
            let c = f.anchor.of_box(block.lo, block.hi);
            let keep = std::mem::replace(&mut self.work.selection.shapes, block.ids);
            self.work.map_selected(|p| {
                let (x, y) = (p[0] - c[0], p[1] - c[1]);
                [c[0] + x * k - y * s, c[1] + x * s + y * k]
            });
            self.work.selection.shapes = keep;
        }
    }

    /// Resizes the chosen shapes together, held by the form's point of the box around them.
    fn scale_together(&mut self, f: &XformForm) {
        self.work.checkpoint();
        let (sx, sy) = (f.sx / 100.0, if f.keep_ratio { f.sx } else { f.sy } / 100.0);
        if let Some(b) = self.box_for(f) {
            let at = f.anchor.of_box(b.lo, b.hi);
            self.work.map_selected(b.along(|p| [at[0] + (p[0] - at[0]) * sx, at[1] + (p[1] - at[1]) * sy]));
        }
    }

    /// Turns the chosen shapes together about the form's pivot.
    fn rotate_together(&mut self, f: &XformForm) {
        self.work.checkpoint();
        let (s, k) = f.angle.to_radians().sin_cos();
        let c = f.pivot;
        self.work.map_moving(|p| {
            let (x, y) = (p[0] - c[0], p[1] - c[1]);
            [c[0] + x * k - y * s, c[1] + x * s + y * k]
        });
    }
}
