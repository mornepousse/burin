//! The keys that change what shows: views, sides, zoom, tabs, panels, tools and forms.

use super::*;
use crate::project::DrawKind;
use crate::ui::drawing::nodes::Become;
use crate::ui::drawing::selection_edit;
use crate::ui::faces;
use crate::ui::keys::Action;

impl WindowLayout {
    /// The tabs of the left panel.
    pub(super) fn tab_keys(&mut self, drawing: &mut DrawingBoard, machining: &mut Machining, k: &KeyPress) {
        let tab = if k.fired(Action::DrawingOrModeling) {
            Some(if self.left_tab == LeftTab::Modeling { LeftTab::Drawing } else { LeftTab::Modeling })
        } else if k.fired(Action::DrawingTab) {
            Some(LeftTab::Drawing)
        } else if k.fired(Action::LayersTab) {
            Some(LeftTab::Layers)
        } else {
            None
        };
        if let Some(tab) = tab {
            self.left_tab = tab;
            self.left_open = true;
            drawing.in_hand.close_form();
            if self.persona == Persona::Machining {
                self.set_persona(drawing, machining, Persona::Design);
            }
        }
    }

    pub(super) fn panel_keys(&mut self, drawing: &mut DrawingBoard, machining: &mut Machining, k: &KeyPress) {
        if k.fired(Action::LeftPanel) {
            if self.persona == Persona::Machining {
                self.set_persona(drawing, machining, Persona::Design);
            } else {
                self.left_open = !self.left_open;
            }
            drawing.view2d.camera.auto_fit = true;
        }
        if k.fired(Action::RightPanel) {
            if self.persona == Persona::Design {
                self.set_persona(drawing, machining, Persona::Machining);
            } else {
                machining.right_open = !machining.right_open;
            }
            drawing.view2d.camera.auto_fit = true;
        }
    }
}

impl App {
    /// Space opens the last drawing form again; with a line being drawn it finishes the line
    /// instead, which is handled by the line tool.
    pub(super) fn repeat_draw_key(&mut self, k: &KeyPress) {
        if self.layout.drawing_here()
            && matches!(self.drawing.in_hand.form, LeftForm::None)
            && matches!(self.drawing.view2d.drag, crate::ui::drawing::types::Drag::None)
            && k.pressed(egui::Key::Space)
        {
            if let Some(kind) = self.shape_forms.last_draw {
                self.start_draw(kind);
            }
        }
    }

    /// The side of the job shown, tiling the windows, and zooming to the job.
    pub(super) fn side_and_zoom_keys(&mut self, k: &KeyPress) {
        if k.fired(Action::TopSide) {
            faces::set_active_face(&mut self.work, &mut self.model3d, 0);
        }
        if k.fired(Action::BottomSide) {
            faces::set_active_face(&mut self.work, &mut self.model3d, 1);
        }
        if k.fired(Action::MultiSided) && self.work.doc.job.two_sided {
            self.model3d.view.carve.multi_sided = !self.model3d.view.carve.multi_sided;
        }
        if k.fired(Action::TileSideBySide) {
            self.layout.tile(&mut self.drawing.view2d, crate::ui::app::Tiling::SideBySide);
        }
        if k.fired(Action::TileStacked) {
            self.layout.tile(&mut self.drawing.view2d, crate::ui::app::Tiling::Stacked);
        }
        if k.fired(Action::ZoomFit) || k.fired(Action::ZoomFitAgain) {
            self.layout.zoom_to_job(&mut self.drawing, &mut self.model3d);
        }
    }

    /// Switching to the zoom box, node or measure tool.
    pub(super) fn tool_switch_keys(&mut self, k: &KeyPress) {
        if k.fired(Action::ZoomBox) && !self.layout.view3d {
            self.drawing.in_hand.tool = if self.drawing.in_hand.tool == Tool2::ZoomBox { Tool2::Select } else { Tool2::ZoomBox };
        }
        if k.fired(Action::NodesOrSelect) && !self.drawing.in_hand.form_to_nodes(&mut self.work) {
            self.drawing.in_hand.tool = if self.drawing.in_hand.tool == Tool2::Nodes { Tool2::Select } else { Tool2::Nodes };
            self.drawing.in_hand.form = LeftForm::None;
        }
        if k.fired(Action::Measure) {
            self.drawing.in_hand.tool = Tool2::Measure;
            self.drawing.in_hand.form = LeftForm::None;
        }
    }

    /// Opening the move, size, rotate, join and align forms, centring and editing a shape.
    pub(super) fn form_keys(&mut self, k: &KeyPress) {
        for (action, form) in [
            (Action::MoveForm, Xform::Move),
            (Action::SizeForm, Xform::Scale),
            (Action::RotateForm, Xform::Rotate),
            (Action::JoinForm, Xform::Join),
            (Action::AlignForm, Xform::Align),
        ] {
            if k.fired(action) {
                self.drawing.in_hand.start_xform(&self.work, &mut self.layout, form);
            }
        }
        if k.fired(Action::CentreOnMaterial) {
            selection_edit::align_selected(&mut self.work, Some(0), Some(0));
        }
        if k.fired(Action::SmoothShapes) {
            self.shape_windows.curve_fit.open_curve_fit(&mut self.layout);
        }
        for (action, into) in [(Action::ArcPart, Become::Arc), (Action::SmoothPart, Become::Smooth)] {
            if k.fired(action) {
                self.drawing.in_hand.tool.change_parts(&mut self.work, &self.shape_windows.curve_fit, into);
            }
        }
        if k.fired(Action::EditShape) {
            self.edit_selected_shape();
        }
    }

    /// Starting to draw each kind of shape.
    pub(super) fn draw_shape_keys(&mut self, k: &KeyPress) {
        for (action, kind) in [
            (Action::DrawLines, DrawKind::Polyline),
            (Action::DrawCircle, DrawKind::Circle),
            (Action::DrawEllipse, DrawKind::Ellipse),
            (Action::DrawRect, DrawKind::Rect),
            (Action::DrawPolygon, DrawKind::Polygon),
            (Action::DrawStar, DrawKind::Star),
            (Action::DrawArc, DrawKind::Arc),
            (Action::DrawCurve, DrawKind::Curve),
            (Action::DrawSpiral, DrawKind::Spiral),
            (Action::DrawText, DrawKind::Text),
            (Action::DrawCode, DrawKind::Code),
        ] {
            if k.fired(action) {
                self.start_draw(kind);
            }
        }
    }
}

/// Redraw, and the 2D and 3D views.
pub(super) fn view_keys(layout: &mut WindowLayout, k: &KeyPress) {
    if k.fired(Action::Refresh) {
        k.ctx.request_repaint();
    }
    if k.fired(Action::View2d) {
        layout.view3d = false;
    }
    if k.fired(Action::View3d) {
        layout.view3d = true;
    }
}
