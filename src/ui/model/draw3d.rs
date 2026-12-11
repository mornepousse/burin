//! The drawing in the 3D view: shown on the top of the material, and worked on there with the
//! same tools as in the 2D view. While it's being worked on, the 2D view's way from the drawing to
//! the screen goes through the 3D view's (`View2dState::lens`).

use crate::ui::app::{App, LeftForm, Tool2};
use crate::ui::drawing::cornerhandle;
use crate::ui::drawing::dimhandle;
use crate::ui::model::view3d::Projection;
use egui::{Painter, PointerButton, Pos2, Rect, Response, Ui};

impl App {
    /// Whether what's under the pointer in the 3D view is the drawing's, rather than a way to turn
    /// the view.
    fn takes_press(&self, p: Pos2) -> bool {
        match (&self.drawing.left, self.drawing.tool) {
            (_, Tool2::Pan | Tool2::ZoomBox) => return false,
            (LeftForm::Draw(_) | LeftForm::Xform(_), _) => return true,
            (_, Tool2::Select) => {}
            _ => return true,
        }
        let near = |at: Pos2| (at - p).length() < 8.0;
        self.drawing.view2d.pick_edge(&self.work, p).is_some()
            || self.drawing.view2d.pick(&self.work, p).is_some_and(|id| self.work.selection.shapes.contains(&id))
            || self.drawing.view2d.handle_rects(crate::ui::drawing::canvas::handles::handle_box(&self.work)).iter().any(|(at, _)| near(*at))
            || self.drawing.view2d.rotate_handles(crate::ui::drawing::canvas::handles::handle_box(&self.work)).into_iter().any(near)
            || (!self.drawing.view2d.rotate_handles(crate::ui::drawing::canvas::handles::handle_box(&self.work)).is_empty()
                && self.work.rotation_centre().is_some_and(|c| near(self.drawing.view2d.to_screen(c))))
            || cornerhandle::corner_handles(&self.drawing, &self.work).into_iter().any(near)
            || dimhandle::dimension_handles(&self.drawing, &self.work).iter().any(|(_, at)| near(*at))
            || self.drawing.curve_text_handle(&self.work).is_some_and(|(_, at)| near(at))
            || self.drawing.rules.dim_at(&self.work.doc, &self.drawing.view2d, p).is_some()
            || self.drawing.view2d.guide_at(&self.work.doc, &self.layout.shown, p).is_some()
    }

    /// Does something with the drawing as the 3D view sees it.
    fn through_lens<R>(&mut self, proj: Projection, rect: Rect, f: impl FnOnce(&mut App) -> R) -> R {
        let (scale, flat_rect) = (self.drawing.view2d.scale, self.drawing.view2d.rect);
        self.drawing.view2d.lens = Some(proj);
        self.drawing.view2d.scale = proj.scale();
        self.drawing.view2d.rect = rect;
        let out = f(self);
        self.drawing.view2d.lens = None;
        self.drawing.view2d.scale = scale;
        self.drawing.view2d.rect = flat_rect;
        out
    }

    /// Lets the drawing's tools work in the 3D view: whether the pointer is taken up by them.
    pub(super) fn draw_in_3d(&mut self, ui: &mut Ui, response: &Response, rect: Rect, proj: Projection) -> bool {
        if !self.layout.view3d || !self.layout.shown.drawing3d {
            return false;
        }
        let press = response.drag_started_by(PointerButton::Primary).then(|| ui.input(|i| i.pointer.press_origin())).flatten();
        let cursor = self.drawing.view2d.cursor;
        self.through_lens(proj, rect, |a| {
            if let Some(p) = press {
                a.drawing.view2d.lens_held = a.takes_press(p);
            }
            let dragging = response.dragged_by(PointerButton::Primary) || response.drag_stopped_by(PointerButton::Primary);
            if a.drawing.view2d.lens_held || !dragging {
                a.drawing.view2d.snap_held_off = ui.input(|i| i.modifiers.alt);
                a.point_at_drawing(ui, response, rect);
            }
        });
        if response.hover_pos().is_none() {
            self.drawing.view2d.cursor = cursor;
        }
        let held = self.drawing.view2d.lens_held;
        if !response.dragged() {
            self.drawing.view2d.lens_held = false;
        }
        held
    }

    /// The drawing, over the picture of the 3D view.
    pub(super) fn paint_drawing_in_3d(&mut self, ui: &mut Ui, painter: &Painter, rect: Rect, proj: Projection) {
        // While sculpting, the pictures may lie over the model, to follow them.
        let overlay = self.model3d.sculpt.as_ref().is_some_and(|s| s.overlay > 0.0);
        if !self.layout.shown.drawing3d || overlay {
            if overlay {
                self.through_lens(proj, rect, |a| a.paint_bitmaps(ui, painter));
            }
            return;
        }
        self.through_lens(proj, rect, |a| {
            if a.model3d.view.carve.sim.is_none() {
                a.paint_bitmaps(ui, painter);
            }
            a.paint_drawing(ui, painter, rect, rect);
        });
    }
}
