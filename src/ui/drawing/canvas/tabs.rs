//! Tabs put on a toolpath's shapes by hand: clicking and sliding them, and drawing them.

use crate::geom::{self, P};
use crate::ui::app::App;
use crate::ui::drawing::types::Drag;
use crate::ui::theme;
use egui::{vec2, Color32, Pos2, Rect, Stroke};

/// How near the pointer must be to a tab or a shape to pick it while putting tabs, in pixels.
const TAB_PICK_PIXELS: f32 = 8.0;

/// The colour a tab is marked in on the drawing.
const TAB_FILL: Color32 = Color32::from_rgb(232, 170, 60);

impl App {
    /// Each visible path as a thin line, with arrows for its direction and a mark where it starts.
    /// Putting tabs on the toolpath form's shapes by hand: a click on a shape puts a tab there, or takes off the tab
    /// nearest the click when one is close enough; a tab pressed and moved slides
    /// along its shape, to the place on it nearest the pointer. A press counts as a click when it
    /// moves no more than 4 pixels, as egui tells clicks from drags.
    pub(super) fn place_tabs(&mut self, response: &egui::Response, press: Option<Pos2>, pointer: Option<Pos2>) {
        let reach = (TAB_PICK_PIXELS / self.drawing.view2d.scale) as f64;
        let (press, pointer) = (press.map(|p| self.drawing.view2d.to_world(p)), pointer.map(|p| self.drawing.view2d.to_world(p)));
        let drag = std::mem::take(&mut self.drawing.view2d.drag);
        let crate::ui::app::RightMode::Op { op, .. } = &mut self.machining.right else {
            self.drawing.view2d.drag = drag;
            return;
        };
        let nearest_tab = |spots: &[P], at: P| {
            spots
                .iter()
                .enumerate()
                .map(|(i, s)| (i, (s[0] - at[0]).hypot(s[1] - at[1])))
                .filter(|(_, d)| *d <= reach)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, _)| i)
        };
        if let Some(at) = press {
            if let Some(i) = nearest_tab(&op.tab_spots, at) {
                self.drawing.view2d.drag = Drag::Tab(i);
            }
            return;
        }
        if let Drag::Tab(i) = drag {
            if let Some(at) = pointer {
                if let (Some((q, _)), Some(spot)) = (crate::cam::toolpath::nearest_on_paths(&op.paths, at), op.tab_spots.get_mut(i)) {
                    *spot = q;
                }
            }
            if !response.drag_stopped() {
                self.drawing.view2d.drag = Drag::Tab(i);
            }
            return;
        }
        self.drawing.view2d.drag = drag;
        if response.clicked() {
            let Some(at) = pointer else { return };
            if let Some(i) = nearest_tab(&op.tab_spots, at) {
                op.tab_spots.remove(i);
            } else if let Some((q, d)) = crate::cam::toolpath::nearest_on_paths(&op.paths, at) {
                if d <= reach {
                    op.tab_spots.push(q);
                }
            }
        }
    }

    /// The tabs put on the drawing, as small bars across the shape where each one stands, its
    /// length along the shape there.
    pub(super) fn paint_tabs(&self, painter: &egui::Painter, op: &crate::cam::toolpath::Op, view: Rect) {
        let half = (op.tab_length / 2.0) as f32 * self.drawing.view2d.scale;
        for spot in &op.tab_spots {
            let c = self.drawing.view2d.to_screen(*spot);
            if !view.contains(c) {
                continue;
            }
            let along = op
                .paths
                .iter()
                .filter_map(|path| geom::tab_direction(path, *spot))
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map_or(vec2(1.0, 0.0), |d| vec2(d.1[0] as f32, -d.1[1] as f32));
            let across = vec2(-along.y, along.x);
            let size = half.max(3.0);
            let corners = [
                c - along * size - across * 3.0,
                c + along * size - across * 3.0,
                c + along * size + across * 3.0,
                c - along * size + across * 3.0,
            ];
            painter.add(egui::Shape::convex_polygon(corners.to_vec(), TAB_FILL, Stroke::new(1.0, theme::SHEET_INK)));
        }
    }
}
