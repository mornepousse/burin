//! Shape editing behind the Drawing tab's forms: transforms, copies, fillets, trimming and more.

use crate::geom::P;
use crate::ui::app::*;
use crate::ui::drawing::turnedbox::TurnedBox;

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

pub(super) use arranging::Block;

// Worked out in the core; other parts of the program still ask for it here.
pub(crate) use crate::corners::FilletKind;

pub(crate) fn anchor_point(lo: P, hi: P, anchor: Datum) -> P {
    match anchor {
        Datum::BottomLeft => lo,
        Datum::BottomRight => [hi[0], lo[1]],
        Datum::TopLeft => [lo[0], hi[1]],
        Datum::TopRight => hi,
        Datum::Centre => [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0],
        Datum::Left => [lo[0], (lo[1] + hi[1]) / 2.0],
        Datum::Right => [hi[0], (lo[1] + hi[1]) / 2.0],
        Datum::Top => [(lo[0] + hi[0]) / 2.0, hi[1]],
        Datum::Bottom => [(lo[0] + hi[0]) / 2.0, lo[1]],
    }
}

impl App {
    /// The box a form works in: turned like the chosen shapes, unless the form says not to.
    pub(super) fn box_for(&self, f: &XformForm) -> Option<TurnedBox> {
        if f.own_box {
            self.turned_box()
        } else {
            self.selected_bbox().map(|(lo, hi)| TurnedBox { angle: 0.0, lo, hi })
        }
    }

    pub(crate) fn apply_xform(&mut self) {
        let LeftForm::Xform(f) = &self.left else { return };
        let f = f.clone();
        // A texture fills the material when nothing is chosen.
        if f.kind == Xform::WaveTexture {
            self.make_wave_texture(&f);
            return;
        }
        let Some((lo, hi)) = self.selected_bbox() else {
            self.status = crate::i18n::tr("Select one or more shapes first.").into();
            return;
        };
        let at = anchor_point(lo, hi, f.anchor);
        match f.kind {
            Xform::Move => {
                self.checkpoint();
                let (dx, dy) = if f.absolute { (f.dx - at[0], f.dy - at[1]) } else { (f.dx, f.dy) };
                self.translate_selected(dx, dy);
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
        self.checkpoint();
        let (sx, sy) = (f.sx / 100.0, if f.keep_ratio { f.sx } else { f.sy } / 100.0);
        for id in self.selected.clone() {
            let keep = std::mem::replace(&mut self.selected, vec![id]);
            if let Some(b) = self.box_for(f) {
                let own = anchor_point(b.lo, b.hi, f.anchor);
                self.map_selected(b.along(|p| [own[0] + (p[0] - own[0]) * sx, own[1] + (p[1] - own[1]) * sy]));
            }
            self.selected = keep;
        }
    }

    /// Turns each chosen shape (a whole piece as one) about the form's point of its own box.
    fn rotate_each(&mut self, f: &XformForm) {
        self.checkpoint();
        let (s, k) = f.angle.to_radians().sin_cos();
        let items = self.selection_in_click_order();
        for block in self.blocks(&items, None) {
            let c = anchor_point(block.lo, block.hi, f.anchor);
            let keep = std::mem::replace(&mut self.selected, block.ids);
            self.map_selected(|p| {
                let (x, y) = (p[0] - c[0], p[1] - c[1]);
                [c[0] + x * k - y * s, c[1] + x * s + y * k]
            });
            self.selected = keep;
        }
    }

    /// Resizes the chosen shapes together, held by the form's point of the box around them.
    fn scale_together(&mut self, f: &XformForm) {
        self.checkpoint();
        let (sx, sy) = (f.sx / 100.0, if f.keep_ratio { f.sx } else { f.sy } / 100.0);
        if let Some(b) = self.box_for(f) {
            let at = anchor_point(b.lo, b.hi, f.anchor);
            self.map_selected(b.along(|p| [at[0] + (p[0] - at[0]) * sx, at[1] + (p[1] - at[1]) * sy]));
        }
    }

    /// Turns the chosen shapes together about the form's pivot.
    fn rotate_together(&mut self, f: &XformForm) {
        self.checkpoint();
        let (s, k) = f.angle.to_radians().sin_cos();
        let c = f.pivot;
        self.map_moving(|p| {
            let (x, y) = (p[0] - c[0], p[1] - c[1]);
            [c[0] + x * k - y * s, c[1] + x * s + y * k]
        });
    }
}
