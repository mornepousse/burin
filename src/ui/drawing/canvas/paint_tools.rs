//! What the tools draw over the shapes: previews, handles, the shape being drawn, the rubber band.

use super::dashes::dashed_within;
use super::picking::box_touches;
use crate::geom::{self, P};
use crate::project::shapes::{fillet_preview, TrimTarget};
use crate::project::{DrawKind, Prim, TurnedBox};
use crate::ui::app::{App, LeftForm, Xform};
use crate::ui::drawing::types::Drag;
use crate::ui::theme;
use egui::{pos2, vec2, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Shape, Stroke, StrokeKind};

impl App {
    /// What a tool will make, shown over the shapes before it is applied: an imported relief's
    /// place, the traced outlines, a distortion's corners, the trim stroke.
    pub(super) fn paint_tool_previews(&self, painter: &egui::Painter) {
        // Where an imported relief will land.
        if let LeftForm::Relief(f) = &self.drawing.left {
            let far = [f.at[0] + f.width, f.at[1] + f.width * f.h as f64 / f.w as f64];
            let (lo, hi) = (self.drawing.view2d.to_screen(f.at), self.drawing.view2d.to_screen(far));
            let outline = [lo, pos2(hi.x, lo.y), hi, pos2(lo.x, hi.y), lo];
            painter.extend(dashed_within(&outline, Stroke::new(1.5, Color32::from_rgb(30, 80, 200)), 6.0, 4.0, painter.clip_rect()));
        }
        // What Trace Bitmap would make.
        for p in self.drawing.pictures.trace_preview.iter() {
            let mut pts: Vec<Pos2> = p.pts.iter().map(|q| self.drawing.view2d.to_screen(*q)).collect();
            if let Some(first) = pts.first().copied() {
                pts.push(first);
            }
            painter.add(Shape::line(pts, Stroke::new(1.5, Color32::from_rgb(30, 110, 230))));
        }
        // The corners of a distortion.
        if let Some(env) = self.drawing.envelope.as_ref().filter(|e| e.has_handles()) {
            let mut outline: Vec<Pos2> = env.corners.iter().map(|c| self.drawing.view2d.to_screen(*c)).collect();
            outline.push(outline[0]);
            painter.extend(dashed_within(&outline, Stroke::new(1.0, Color32::from_rgb(30, 80, 200)), 5.0, 4.0, painter.clip_rect()));
            for c in &env.corners {
                let r = Rect::from_center_size(self.drawing.view2d.to_screen(*c), vec2(9.0, 9.0));
                painter.rect_filled(r, 0.0, Color32::from_rgb(30, 80, 200));
                painter.rect_stroke(r, 0.0, Stroke::new(1.0, Color32::WHITE), StrokeKind::Inside);
            }
        }
        if let Some(stroke) = &self.drawing.trim_stroke {
            painter.add(Shape::line(stroke.trail.clone(), Stroke::new(1.5, theme::PICK)));
        }
    }

    /// The Select tool's frame, resize and turn handles, and the box where a typed value shows.
    pub(super) fn paint_selection_handles(&self, ui: &egui::Ui, painter: &egui::Painter) {
        // A turned box is drawn, as its handles alone don't tell how far it's turned.
        if let Some(b) = self.handle_box().filter(TurnedBox::is_turned) {
            let mut edge = b.corners().map(|c| self.drawing.view2d.to_screen(c)).to_vec();
            edge.push(edge[0]);
            painter.extend(Shape::dashed_line(&edge, Stroke::new(1.0, theme::PICK.gamma_multiply(0.6)), 3.0, 4.0));
        }
        for (h, _) in self.handle_rects() {
            let r = Rect::from_center_size(h, vec2(8.0, 8.0));
            painter.rect_filled(r, 0.0, Color32::WHITE);
            painter.rect_stroke(r, 0.0, Stroke::new(1.0, theme::SHEET_INK), StrokeKind::Inside);
        }
        if matches!(self.drawing.view2d.drag, Drag::Move { .. } | Drag::Rotate { .. } | Drag::Scale { .. }) {
            if let Some(at) = ui.ctx().pointer_latest_pos() {
                let shown = if self.drawing.typed.is_empty() {
                    crate::i18n::tr("Type a value, then Enter").to_string()
                } else {
                    self.drawing.typed.clone()
                };
                let r = painter.text(at + vec2(16.0, 18.0), egui::Align2::LEFT_TOP, shown, egui::FontId::proportional(12.5), theme::TEXT());
                painter.rect_filled(r.expand(4.0), 4.0, theme::CARD());
                painter.text(
                    at + vec2(16.0, 18.0),
                    egui::Align2::LEFT_TOP,
                    if self.drawing.typed.is_empty() {
                        crate::i18n::tr("Type a value, then Enter").to_string()
                    } else {
                        self.drawing.typed.clone()
                    },
                    egui::FontId::proportional(12.5),
                    theme::TEXT(),
                );
            }
        }
        let turning = self.rotate_handles();
        for h in &turning {
            painter.circle(*h, 4.5, Color32::WHITE, Stroke::new(1.0, theme::PICK));
        }
        if let (false, Some(c)) = (turning.is_empty(), self.work.rotation_centre()) {
            let c = self.drawing.view2d.to_screen(c);
            let line = Stroke::new(1.5, theme::PICK);
            painter.circle_stroke(c, 5.0, line);
            painter.line_segment([c - vec2(8.0, 0.0), c + vec2(8.0, 0.0)], line);
            painter.line_segment([c - vec2(0.0, 8.0), c + vec2(0.0, 8.0)], line);
        }
    }

    /// The Nodes tool: the points of the chosen shapes, a curve's with their handles.
    pub(super) fn paint_node_handles(&self, painter: &egui::Painter) {
        let blue = Color32::from_rgb(40, 80, 220);
        self.paint_picked_parts(painter);
        for v in self.work.chosen_vectors() {
            if let Prim::Bezier { anchors, .. } = &v.prim {
                // A curve: its anchors, each with its handles on thin lines.
                for a in anchors {
                    let at = self.drawing.view2d.to_screen(a.at);
                    for h in [a.back, a.on] {
                        if h != a.at {
                            let hs = self.drawing.view2d.to_screen(h);
                            painter.line_segment([at, hs], Stroke::new(1.0, Color32::from_rgb(120, 130, 150)));
                            painter.circle_filled(hs, 3.5, Color32::WHITE);
                            painter.circle_stroke(hs, 3.5, Stroke::new(1.2, blue));
                        }
                    }
                }
                for (k, a) in anchors.iter().enumerate() {
                    let picked = self.work.selection.picked_nodes.contains(&(v.id, k));
                    self.paint_anchor(painter, a, picked, blue);
                }
                continue;
            }
            for n in v.paths.iter().flat_map(|p| p.pts.iter()) {
                let r = Rect::from_center_size(self.drawing.view2d.to_screen(*n), vec2(6.0, 6.0));
                painter.rect_filled(r, CornerRadius::ZERO, blue);
            }
            for (id, k) in self.live_picked_nodes() {
                if let Some(p) = v.paths.first().filter(|_| id == v.id).and_then(|p| p.pts.get(k)) {
                    self.paint_anchor(painter, &crate::bezier::Anchor::corner(*p), true, blue);
                }
            }
        }
    }

    /// The parts of lines between the picked points, which the point tool can make arcs or smooth.
    fn paint_picked_parts(&self, painter: &egui::Painter) {
        for part in self.picked_part_lines() {
            let pts: Vec<Pos2> = part.iter().map(|q| self.drawing.view2d.to_screen(*q)).collect();
            painter.add(Shape::line(pts, Stroke::new(3.0, theme::ACCENT.gamma_multiply(0.6))));
        }
    }

    fn paint_anchor(&self, painter: &egui::Painter, a: &crate::bezier::Anchor, picked: bool, blue: Color32) {
        let at = self.drawing.view2d.to_screen(a.at);
        // Picked points are drawn hollow and larger, in the accent colour.
        let (size, colour) = if picked { (5.5, theme::ACCENT) } else { (4.0, blue) };
        let ring = Stroke::new(2.0, colour);
        match a.kind() {
            crate::bezier::Kind::Smooth => {
                painter.circle_filled(at, size, if picked { Color32::WHITE } else { colour });
                if picked {
                    painter.circle_stroke(at, size, ring);
                }
            }
            crate::bezier::Kind::Smart => {
                let d = size + 1.0;
                let diamond = vec![at + vec2(0.0, -d), at + vec2(d, 0.0), at + vec2(0.0, d), at + vec2(-d, 0.0)];
                painter.add(Shape::convex_polygon(
                    diamond,
                    if picked { Color32::WHITE } else { colour },
                    if picked { ring } else { Stroke::NONE },
                ));
            }
            crate::bezier::Kind::Sharp => {
                let r = Rect::from_center_size(at, vec2(size * 1.75, size * 1.75));
                painter.rect_filled(r, CornerRadius::ZERO, if picked { Color32::WHITE } else { colour });
                if picked {
                    painter.rect_stroke(r, CornerRadius::ZERO, ring, egui::StrokeKind::Middle);
                }
            }
        }
    }

    /// The shape the Draw form is making: its outline, the points of a line so far, the cursor's place.
    pub(super) fn paint_shape_in_progress(&self, painter: &egui::Painter, f: &crate::project::DrawForm) {
        let preview = Stroke::new(1.0, Color32::from_rgb(0, 110, 230));
        // A text or a code shows as it will be while its form is open: its font, size and place change it.
        if matches!(self.drawing.view2d.drag, Drag::Draw { .. })
            || (f.kind == DrawKind::Text && !f.text.trim().is_empty())
            || f.kind == DrawKind::Code
        {
            if let Some(prim) = f.prim() {
                for p in prim.paths() {
                    let mut pts: Vec<Pos2> = p.pts.iter().map(|q| self.drawing.view2d.to_screen(*q)).collect();
                    if p.closed && !pts.is_empty() {
                        pts.push(pts[0]);
                    }
                    painter.add(Shape::line(pts, preview));
                }
            }
        }
        if !f.points.is_empty() {
            self.paint_line_so_far(painter, f, preview);
        }
        if let Some(c) = self.drawing.view2d.cursor {
            let at = self.drawing.view2d.to_screen(c) + vec2(14.0, 14.0);
            let zero = self.work.doc.job.origin();
            let ink = if self.drawing.view2d.lens.is_some() { theme::TEXT() } else { Color32::BLACK };
            let text = format!("X:{:.4}\nY:{:.4}", c[0] - zero[0], c[1] - zero[1]);
            painter.text(at, Align2::LEFT_TOP, text, FontId::proportional(12.0), ink);
        }
        self.paint_line_tool(painter);
    }

    /// A polyline or curve's points so far, with where the next click would put one.
    fn paint_line_so_far(&self, painter: &egui::Painter, f: &crate::project::DrawForm, preview: Stroke) {
        let bent = self.bent_line(&f.points).filter(|_| f.kind == DrawKind::Polyline);
        let mut pts: Vec<P> = if f.kind == DrawKind::Curve { geom::smooth_curve(&f.points) } else { f.points.clone() };
        if let Some(c) = self.drawing.view2d.cursor.filter(|_| !self.drawing.line_tool.pulling) {
            // Where the click would put the next point, its angle said when it is held.
            let (at, held) = self.line_point(c, f.points.last().copied());
            pts.push(at);
            if let Some(a) = held {
                let label = self.drawing.view2d.to_screen(at) + vec2(14.0, -18.0);
                painter.text(
                    label,
                    Align2::LEFT_BOTTOM,
                    format!("{}°", crate::cam::toolpath::trim(a)),
                    FontId::proportional(12.0),
                    theme::ACCENT,
                );
            }
        }
        // Bent: the same points, the last one the pointer's, with their handles.
        if let Some(mut anchors) = bent {
            anchors.extend(pts.iter().skip(f.points.len()).map(|p| crate::bezier::Anchor::corner(*p)));
            pts = crate::bezier::sample(&anchors, false);
        }
        painter.add(Shape::line(pts.iter().map(|q| self.drawing.view2d.to_screen(*q)).collect(), preview));
        for q in &f.points {
            painter.circle_filled(self.drawing.view2d.to_screen(*q), 3.0, Color32::from_rgb(0, 110, 230));
        }
    }

    /// The rubber band of a box drag (node box, selection box, zoom box).
    pub(super) fn paint_drag_box(&self, ui: &egui::Ui, painter: &egui::Painter) {
        match &self.drawing.view2d.drag {
            Drag::NodeBox(start) => {
                if let Some(p) = ui.input(|i| i.pointer.latest_pos()) {
                    let r = Rect::from_two_pos(*start, p);
                    painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(255, 138, 40, 24));
                    painter.rect_stroke(r, 0.0, Stroke::new(1.0, theme::ACCENT), StrokeKind::Inside);
                }
            }
            Drag::Box(start) => {
                if let Some(p) = ui.input(|i| i.pointer.latest_pos()) {
                    // Blue and solid takes what is inside; green and dashed also takes what it touches.
                    let r = Rect::from_two_pos(*start, p);
                    if box_touches(*start, p) {
                        let green = Color32::from_rgb(20, 150, 70);
                        painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(20, 150, 70, 28));
                        let outline = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
                        painter.extend(dashed_within(&outline, Stroke::new(1.0, green), 5.0, 4.0, painter.clip_rect()));
                    } else {
                        painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(0, 110, 230, 28));
                        painter.rect_stroke(r, 0.0, Stroke::new(1.0, Color32::from_rgb(0, 110, 230)), StrokeKind::Inside);
                    }
                }
            }
            Drag::Zoom(start) => {
                if let Some(p) = ui.input(|i| i.pointer.latest_pos()) {
                    painter.rect_stroke(Rect::from_two_pos(*start, p), 0.0, Stroke::new(1.0, Color32::BLACK), StrokeKind::Inside);
                }
            }
            _ => {}
        }
    }

    /// What the Smooth Shapes window would make, over the shapes, before it's applied.
    pub(super) fn paint_curve_fit_preview(&self, painter: &egui::Painter) {
        if let Some(preview) = self.shape_windows.curve_fit.preview.as_ref().filter(|_| self.shape_windows.curve_fit.open) {
            let pink = Color32::from_rgb(220, 0, 200);
            let ink = Stroke::new(1.4, pink);
            for p in preview.result.shapes.iter().flat_map(|s| &s.1.paths) {
                let mut pts: Vec<Pos2> = p.pts.iter().map(|q| self.drawing.view2d.to_screen(*q)).collect();
                if p.closed {
                    if let Some(first) = pts.first().copied() {
                        pts.push(first);
                    }
                }
                painter.add(egui::Shape::line(pts, ink));
            }
            // The few points the line now has.
            for at in preview.result.anchors() {
                painter.rect_filled(Rect::from_center_size(self.drawing.view2d.to_screen(at), vec2(5.0, 5.0)), CornerRadius::ZERO, pink);
            }
        }
    }

    /// The tools that act on a line under a click (trim, fillet) show beforehand what they will take:
    /// a reticle caught on the line or corner, and the stretch or corner itself lit.
    pub(super) fn paint_edit_reticle(&self, painter: &egui::Painter) {
        let LeftForm::Xform(f) = &self.drawing.left else { return };
        if f.kind == Xform::WaveTexture {
            if let Some((_, lines)) = &self.drawing.wave_preview {
                let ink = Stroke::new(1.0, Color32::from_rgb(40, 130, 210));
                for l in lines {
                    painter.add(egui::Shape::line(l.pts.iter().map(|q| self.drawing.view2d.to_screen(*q)).collect(), ink));
                }
            }
            return;
        }
        let Some(w) = self.drawing.view2d.cursor else { return };
        let reach = (8.0 / self.drawing.view2d.scale) as f64;
        let red = Color32::from_rgb(210, 40, 40);
        let reticle = |at: Pos2, ink: Color32| {
            let s = Stroke::new(1.3, ink);
            painter.circle_stroke(at, 6.0, s);
            painter.line_segment([at - vec2(11.0, 0.0), at - vec2(3.0, 0.0)], s);
            painter.line_segment([at + vec2(3.0, 0.0), at + vec2(11.0, 0.0)], s);
            painter.line_segment([at - vec2(0.0, 11.0), at - vec2(0.0, 3.0)], s);
            painter.line_segment([at + vec2(0.0, 3.0), at + vec2(0.0, 11.0)], s);
        };
        match f.kind {
            Xform::Trim => {
                if let Some((stretch, on, crossed)) =
                    TrimTarget::at(&self.work.doc.vectors, self.work.doc.sight(), w, reach).map(|t| t.preview())
                {
                    let pts: Vec<Pos2> = stretch.iter().map(|q| self.drawing.view2d.to_screen(*q)).collect();
                    let ink = if crossed { red } else { red.gamma_multiply(0.45) };
                    painter.add(egui::Shape::line(pts, Stroke::new(3.0, ink)));
                    reticle(self.drawing.view2d.to_screen(on), red);
                }
            }
            Xform::Fillet => {
                if let Some((corner, arc)) =
                    fillet_preview(&self.work.doc.vectors, self.work.doc.sight(), &self.work.doc.fillets, (w, reach), f.distance, f.fillet)
                {
                    if let Some(arc) = arc {
                        let pts: Vec<Pos2> = arc.iter().map(|q| self.drawing.view2d.to_screen(*q)).collect();
                        painter.add(egui::Shape::line(pts, Stroke::new(2.5, theme::ACCENT)));
                    }
                    reticle(self.drawing.view2d.to_screen(corner), theme::ACCENT);
                }
            }
            _ => {}
        }
    }
}
