//! The 2D view: rulers, material sheet, shapes and the mouse tools.

use super::types::Drag;
use crate::project::DrawKind;
use crate::ui::app::{App, LeftForm, Tool2};
use crate::ui::menus::help;
use egui::{pos2, Rect, Sense};
use rulers::paint_rulers;

mod camera;
mod dashes;
mod draw_tools;
mod grid;
mod grid_settings;
pub(in crate::ui) mod handles;
mod nodes_tool;
mod paint_shapes;
mod paint_toolpaths;
mod paint_tools;
mod painting;
mod picking;
mod pointer;
mod rulers;
mod select_tool;
mod tabs;
mod trim_tool;
mod typed_values;
mod view2d_state;
mod xform_tools;
mod zoom;

#[cfg(test)]
mod tests;

pub(crate) use camera::Camera2d;
pub(crate) use dashes::dashed_within;
pub(in crate::ui) use grid_settings::{grid_menu, grid_spacing_field};
pub(crate) use paint_toolpaths::{off_to_one_side, MOST_UNSEEN_PIXELS};
pub(in crate::ui) use picking::visible_vectors;
pub(in crate::ui::drawing) use pointer::PointerNow;
pub(crate) use trim_tool::TrimTool;
pub(crate) use typed_values::typed_numbers;
pub(crate) use view2d_state::View2dState;

/// How wide the rulers along the top and the left of the drawing are, in points.
const RULER_WIDTH: f32 = 24.0;

/// How thick the scroll bars along the bottom and the right of the drawing are, in points.
const SCROLL_BAR_WIDTH: f32 = 16.0;

impl App {
    pub(crate) fn view_2d(&mut self, ui: &mut egui::Ui, full: Rect) {
        let sheet_rect = Rect::from_min_max(
            pos2(full.left() + RULER_WIDTH + 1.0, full.top() + RULER_WIDTH + 1.0),
            pos2(full.right() - SCROLL_BAR_WIDTH, full.bottom() - SCROLL_BAR_WIDTH),
        );
        if self.drawing.view2d.camera.auto_fit && sheet_rect != self.drawing.view2d.camera.rect {
            self.drawing.view2d.camera.fit_view(&self.work.doc, sheet_rect);
        }
        self.drawing.view2d.camera.rect = sheet_rect;
        self.layout.view_rect = sheet_rect;

        let response = ui.allocate_rect(sheet_rect, Sense::click_and_drag());
        self.drawing.view2d.snap_held_off = ui.input(|i| i.modifiers.alt);
        self.point_at_drawing(ui, &response, sheet_rect);
        // For a picture of a menu: BURIN_MENU_SHOT=1 shows the right-click menu open in the
        // middle of the view, BURIN_MENU_SHOT=edit or file a menu of the top bar.
        if let Some(which) = std::env::var_os("BURIN_MENU_SHOT") {
            let at = sheet_rect.center();
            egui::Area::new(egui::Id::unique("menu-shot")).fixed_pos(at).order(egui::Order::Foreground).show(ui.ctx(), |ui| {
                egui::Frame::menu(ui.style()).show(ui, |ui| {
                    // Laid out as a menu of the top bar: entries the menu's width.
                    ui.with_layout(egui::Layout::top_down_justified(egui::Align::LEFT), |ui| {
                        ui.set_max_width(320.0);
                        match which.to_str() {
                            Some("edit") => self.edit_menu(ui),
                            Some("file") => self.file_menu(ui, true),
                            Some("help") => help::help_menu(&mut self.help, &mut self.work.notices, ui),
                            _ => self.canvas_menu(ui),
                        }
                    });
                });
            });
        }
        // Guides are pulled out of the rulers.
        let top = Rect::from_min_max(pos2(sheet_rect.left(), full.top()), pos2(sheet_rect.right(), sheet_rect.top()));
        let side = Rect::from_min_max(pos2(full.left(), sheet_rect.top()), pos2(sheet_rect.left(), sheet_rect.bottom()));
        for (rect, vertical, name) in [(top, false, crate::i18n::tr("Top ruler")), (side, true, crate::i18n::tr("Side ruler"))] {
            let ruler = ui
                .interact(rect, ui.scope_id().with(name), Sense::drag())
                .on_hover_text(crate::i18n::tr("Drag onto the sheet to add a guide line"));
            crate::ui::label_widget(&ruler, name);
            if ruler.drag_started() {
                self.work.checkpoint();
                self.drawing.view2d.guides_shown = true;
                self.work.doc.guides.push(crate::project::Guide::straight(vertical, -1e6));
                self.drawing.view2d.drag = Drag::Guide(self.work.doc.guides.len() - 1);
            }
        }
        if let Drag::Guide(index) = self.drawing.view2d.drag {
            let (at, down) = ui.input(|i| (i.pointer.latest_pos(), i.pointer.primary_down()));
            self.drawing.view2d.drag_guide(&mut self.work, index, at, down, sheet_rect);
        }
        self.paint_sheet(ui, sheet_rect);
        self.sheet_tabs(ui, sheet_rect);
        paint_rulers(&self.drawing.view2d, &self.work.doc, ui, full, sheet_rect);
        self.drawing.view2d.camera.scrollbars(&self.work.doc.job, ui, sheet_rect);
    }

    /// What the pointer does to the drawing, its right clicks too.
    pub(crate) fn point_at_drawing(&mut self, ui: &egui::Ui, response: &egui::Response, rect: Rect) {
        // A right click ends a line being drawn; otherwise it opens the menu below.
        let drawing_line =
            matches!(&self.drawing.in_hand.form, LeftForm::Draw(f) if matches!(f.kind, DrawKind::Polyline | DrawKind::Curve));
        // A right click leaves a shape's form (circle, rectangle...), as Escape does.
        let shape_form = matches!(&self.drawing.in_hand.form, LeftForm::Draw(f) if !matches!(f.kind, DrawKind::Polyline | DrawKind::Curve));
        self.handle_pointer(ui, response, rect);
        if shape_form && response.secondary_clicked() {
            self.drawing.in_hand.close_form();
            self.drawing.in_hand.tool = Tool2::Select;
            self.work.notices.status = crate::i18n::tr("Form closed.").into();
        }
        if !drawing_line && !shape_form && self.drawing.in_hand.tool != Tool2::Pan {
            // The shape under the pointer is what the menu is about, unless it is already among
            // the chosen ones.
            if response.secondary_clicked() {
                let at = response.interact_pointer_pos();
                let shape = at.and_then(|p| self.drawing.view2d.camera.pick(&self.work, p));
                if let Some(id) = shape {
                    if !self.work.selection.shapes.contains(&id) {
                        self.work.selection.shapes = vec![id];
                    }
                }
                // On a dimension, or a guide with no shape under it: their own menus.
                self.drawing.rules.dim.menu = at.and_then(|p| self.drawing.rules.dim_at(&self.work.doc, &self.drawing.view2d.camera, p));
                self.drawing.guides.menu = if shape.is_none() && self.drawing.rules.dim.menu.is_none() {
                    at.and_then(|p| self.drawing.view2d.any_guide_at(&self.work.doc, p))
                } else {
                    None
                };
            }
            response.context_menu(|ui| match (self.drawing.rules.dim.menu, self.drawing.guides.menu) {
                (Some(i), _) => self.drawing.rules.dimension_menu(&mut self.work, ui, i),
                (None, Some(i)) => self.drawing.guides.menu_items(&mut self.work, &mut self.drawing.view2d, ui, i),
                (None, None) => self.canvas_menu(ui),
            });
        }
    }
}
