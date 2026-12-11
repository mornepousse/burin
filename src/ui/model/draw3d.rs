//! The drawing in the 3D view: shown on the top of the material, and worked on there with the
//! same tools as in the 2D view. While it's being worked on, the 2D view's way from the drawing to
//! the screen goes through the 3D view's (`Camera2d::lens`).

use crate::ui::app::{App, DrawingBoard, LeftForm, Tool2, Work};
use crate::ui::drawing::{cornerhandle, dimhandle};
use crate::ui::model::view3d::Projection;
use egui::{Painter, PointerButton, Pos2, Rect, Response, Ui};

impl DrawingBoard {
    /// Whether what's under the pointer in the 3D view is the drawing's, rather than a way to turn
    /// the view.
    fn takes_press(&self, work: &Work, p: Pos2) -> bool {
        match (&self.in_hand.form, self.in_hand.tool) {
            (_, Tool2::Pan | Tool2::ZoomBox) => return false,
            (LeftForm::Draw(_) | LeftForm::Xform(_), _) => return true,
            (_, Tool2::Select) => {}
            _ => return true,
        }
        let near = |at: Pos2| (at - p).length() < 8.0;
        self.view2d.camera.pick_edge(work, p).is_some()
            || self.view2d.camera.pick(work, p).is_some_and(|id| work.selection.shapes.contains(&id))
            || self.view2d.camera.handle_rects(crate::ui::drawing::canvas::handles::handle_box(work)).iter().any(|(at, _)| near(*at))
            || self.view2d.camera.rotate_handles(crate::ui::drawing::canvas::handles::handle_box(work)).into_iter().any(near)
            || (!self.view2d.camera.rotate_handles(crate::ui::drawing::canvas::handles::handle_box(work)).is_empty()
                && work.rotation_centre().is_some_and(|c| near(self.view2d.camera.to_screen(c))))
            || cornerhandle::corner_handles(self, work).into_iter().any(near)
            || dimhandle::dimension_handles(self, work).iter().any(|(_, at)| near(*at))
            || self.in_hand.curve_text_handle(work, &self.view2d.camera).is_some_and(|(_, at)| near(at))
            || self.rules.dim_at(&work.doc, &self.view2d.camera, p).is_some()
            || self.view2d.guide_at(&work.doc, p).is_some()
    }
}

impl App {
    /// Lets the drawing's tools work in the 3D view: whether the pointer is taken up by them.
    pub(super) fn draw_in_3d(&mut self, ui: &mut Ui, response: &Response, rect: Rect, proj: Projection) -> bool {
        if !self.layout.view3d || !self.layout.shown.drawing3d {
            return false;
        }
        let press = response.drag_started_by(PointerButton::Primary).then(|| ui.input(|i| i.pointer.press_origin())).flatten();
        let cursor = self.drawing.view2d.cursor;
        self.through_lens(proj, rect, |a| {
            if let Some(p) = press {
                a.drawing.view2d.lens_held = a.drawing.takes_press(&a.work, p);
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
                self.through_lens(proj, rect, |a| a.drawing.paint_bitmaps(&mut a.work, &a.model3d, ui, painter));
            }
            return;
        }
        self.through_lens(proj, rect, |a| {
            if a.model3d.view.carve.sim.is_none() {
                a.drawing.paint_bitmaps(&mut a.work, &a.model3d, ui, painter);
            }
            a.paint_drawing(ui, painter, rect, rect);
        });
    }

    /// Does something with the drawing as the 3D view sees it.
    fn through_lens<R>(&mut self, proj: Projection, rect: Rect, f: impl FnOnce(&mut App) -> R) -> R {
        let (scale, flat_rect) = (self.drawing.view2d.camera.scale, self.drawing.view2d.camera.rect);
        self.drawing.view2d.camera.lens = Some(proj);
        self.drawing.view2d.camera.scale = proj.scale();
        self.drawing.view2d.camera.rect = rect;
        let out = f(self);
        self.drawing.view2d.camera.lens = None;
        self.drawing.view2d.camera.scale = scale;
        self.drawing.view2d.camera.rect = flat_rect;
        out
    }
}
