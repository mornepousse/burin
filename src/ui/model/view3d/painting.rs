//! What the 3D view paints: the backdrop, the picture of the surface, the marks of the material, the toolpaths and the tool.

use super::projection::Projection;
use crate::ui::app::App;
use egui::epaint::{Mesh, Vertex};
use egui::{pos2, vec2, Color32, Pos2, Rect, Shape, Stroke};
use std::sync::Arc;

/// The spot of the interface's texture that is plain white, for triangles of one colour (texture
/// coordinates, from 0 to 1).
const WHITE_UV: Pos2 = egui::epaint::WHITE_UV;

impl App {
    fn gradient_background(painter: &egui::Painter, rect: Rect) {
        let mut mesh = Mesh::default();
        let (top, bottom) = (crate::ui::theme::BACKDROP_TOP(), crate::ui::theme::BACKDROP_BOTTOM());
        for (p, c) in [(rect.left_top(), top), (rect.right_top(), top), (rect.right_bottom(), bottom), (rect.left_bottom(), bottom)] {
            mesh.vertices.push(Vertex { pos: p, uv: WHITE_UV, color: c });
        }
        mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
        painter.add(Shape::mesh(Arc::new(mesh)));
    }

    /// The backdrop: a gradient, or the plain top colour.
    pub(super) fn paint_backdrop(&self, painter: &egui::Painter, rect: Rect) {
        if self.layout.shown.shaded_background {
            Self::gradient_background(painter, rect);
        } else {
            // Plain, both ends are painted with the top colour.
            painter.rect_filled(rect, 0.0, crate::ui::theme::BACKDROP_TOP());
        }
    }

    /// The last picture, and a word on it when a sharper one is taking a while.
    pub(super) fn paint_picture(&self, painter: &egui::Painter, rect: Rect) {
        if let Some(cache) = &self.model3d.surface.mesh {
            let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            painter.image(cache.texture.id(), rect, whole, Color32::WHITE);
        }
        // Saying so once it's been a moment, so a slow computer doesn't look stuck.
        if let Some(job) = self
            .model3d
            .surface
            .job
            .as_ref()
            .filter(|j| j.key.fine && !self.model3d.carve.anim.playing && j.started.elapsed().as_secs_f32() > 0.5)
        {
            let seconds = job.started.elapsed().as_secs_f32() as u32;
            painter.text(
                rect.left_bottom() + vec2(10.0, -10.0),
                egui::Align2::LEFT_BOTTOM,
                tf!("Sharpening the picture... {seconds} s"),
                egui::FontId::proportional(12.0),
                crate::ui::theme::MUTED(),
            );
        }
    }

    /// The grid, the material's outline and the job's zero.
    pub(super) fn paint_stock_marks(&self, painter: &egui::Painter, proj: &Projection, job: &crate::project::Job) {
        // The grid lies on the top of the material.
        if self.drawing.view2d.grid {
            let (w, h) = (job.width, job.height);
            let step = crate::geom::nice_step(w.max(h) / 12.0);
            let stroke = Stroke::new(1.0, Color32::from_rgba_unmultiplied(50, 34, 18, 110));
            let flat = |x: f64, y: f64| proj.project(x as f32, y as f32, 0.002);
            let mut x = 0.0;
            while x <= w + crate::geom::SAME {
                painter.line_segment([flat(x, 0.0), flat(x, h)], stroke);
                x += step;
            }
            let mut y = 0.0;
            while y <= h + crate::geom::SAME {
                painter.line_segment([flat(0.0, y), flat(w, y)], stroke);
                y += step;
            }
        }

        // The material's outline, and where the job's zero is (View menu).
        if self.layout.shown.block {
            let (w, h, t) = (job.width as f32, job.height as f32, job.thickness as f32);
            let edge = Stroke::new(1.0, Color32::from_rgba_unmultiplied(230, 230, 235, 170));
            let corner = |x: f32, y: f32, z: f32| proj.project(x, y, z);
            for z in [0.0, -t] {
                for (a, b) in [((0.0, 0.0), (w, 0.0)), ((w, 0.0), (w, h)), ((w, h), (0.0, h)), ((0.0, h), (0.0, 0.0))] {
                    painter.line_segment([corner(a.0, a.1, z), corner(b.0, b.1, z)], edge);
                }
            }
            for (x, y) in [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)] {
                painter.line_segment([corner(x, y, 0.0), corner(x, y, -t)], edge);
            }
        }
        if self.layout.shown.origin {
            let o = self.work.doc.job.origin();
            let (ox, oy) = (o[0] as f32, o[1] as f32);
            let long = (job.width.max(job.height) * 0.12) as f32;
            let at = proj.project(ox, oy, 0.0);
            for (end, colour) in [
                ((ox + long, oy, 0.0), Color32::from_rgb(230, 70, 60)),
                ((ox, oy + long, 0.0), Color32::from_rgb(80, 200, 90)),
                ((ox, oy, long), Color32::from_rgb(80, 140, 240)),
            ] {
                painter.line_segment([at, proj.project(end.0, end.1, end.2)], Stroke::new(2.0, colour));
            }
        }
    }

    /// The cutting paths.
    pub(super) fn paint_toolpaths_3d(&self, painter: &egui::Painter, proj: &Projection, rect: Rect) {
        // Cutting paths: blue where cutting, red where travelling, cyan going down, green coming up, purple across.
        if self.layout.shown.toolpaths {
            let view = rect.expand(12.0);
            // With the Multi-Sided View on, the other side's toolpaths show too, where they really
            // cut: turned over the way the job flips, coming up from under the block.
            let both = self.model3d.carve.multi_sided && self.work.doc.job.two_sided;
            for tp in self.work.doc.toolpaths.iter().filter(|t| t.visible && (both || self.work.doc.side().has_toolpath(t))) {
                let turned = both && !self.work.doc.side().has_toolpath(tp);
                self.paint_toolpath_3d(painter, proj, view, tp, turned);
            }
        }
    }

    /// One toolpath's moves, each kind in its colour; `turned` when it belongs to the other side
    /// and is shown where it really cuts. What falls outside `view` isn't drawn.
    fn paint_toolpath_3d(&self, painter: &egui::Painter, proj: &Projection, view: Rect, tp: &crate::project::Toolpath, turned: bool) {
        let (w, h, t, around_y) =
            (self.work.doc.job.width, self.work.doc.job.height, self.work.doc.job.thickness, self.work.doc.job.flip_around_y);
        let place = |p: [f64; 3]| -> [f64; 3] {
            if !turned {
                p
            } else if around_y {
                [w - p[0], p[1], -t - p[2]]
            } else {
                [p[0], h - p[1], -t - p[2]]
            }
        };
        let mut line: Vec<Pos2> = Vec::new();
        let mut fast = crate::cam::toolpath::MoveKind::Cut;
        let mut last: Option<Pos2> = None;
        let mut last_at: Option<[f64; 3]> = None;
        let shown = [true, self.layout.shown.rapids, self.layout.shown.plunges, self.layout.shown.retracts, self.layout.shown.joins];
        let flush = |points: &mut Vec<Pos2>, kind: crate::cam::toolpath::MoveKind| {
            if points.len() >= 2 && shown[kind as usize] {
                painter.add(Shape::line(std::mem::take(points), Stroke::new(1.0, move_colour(kind))));
            } else {
                points.clear();
            }
        };
        let round = self.moves_round_zones(&tp.moves, tp.op.tool.dia);
        for m in crate::cam::toolpath::working_moves(&round) {
            let at = place(m.p);
            let q = proj.project(at[0] as f32, at[1] as f32, at[2] as f32);
            let kind = last_at.map_or(crate::cam::toolpath::MoveKind::Cut, |from| crate::cam::toolpath::move_kind(from, m));
            last_at = Some(m.p);
            let Some(p) = last else {
                last = Some(q);
                continue;
            };
            // What can't be seen isn't drawn: moves too small to show, and those off the screen.
            if kind == fast && (q - p).length() < crate::ui::drawing::canvas::MOST_UNSEEN_PIXELS {
                continue;
            }
            last = Some(q);
            if kind != fast {
                flush(&mut line, fast);
                fast = kind;
            }
            if crate::ui::drawing::canvas::off_to_one_side(p, q, view) {
                flush(&mut line, fast);
                continue;
            }
            if line.is_empty() {
                line.push(p);
            }
            line.push(q);
        }
        flush(&mut line, fast);
    }

    /// The tool where the animation has it.
    pub(super) fn paint_tool_3d(&self, painter: &egui::Painter, proj: &Projection, job: &crate::project::Job) {
        if self.layout.shown.tool {
            if let Some((p, index)) = self.model3d.carve.anim.tool_at {
                if let Some(tp) = self.work.doc.toolpaths.get(index) {
                    let (x, y, z) = (p[0] as f32, p[1] as f32, p[2] as f32);
                    let long = job.width.max(job.height) as f32 * 0.14;
                    let px = proj.scale * tp.op.tool.dia as f32;
                    let (tip, neck, top) = (proj.project(x, y, z), proj.project(x, y, z + long * 0.5), proj.project(x, y, z + long));
                    painter.line_segment([tip, neck], Stroke::new(px.max(3.0), Color32::from_rgb(214, 180, 70)));
                    painter.line_segment([neck, top], Stroke::new(px.max(3.0) * 1.3, Color32::from_rgb(150, 150, 160)));
                }
            }
        }
    }
}

/// The colour each kind of move is drawn in.
fn move_colour(kind: crate::cam::toolpath::MoveKind) -> egui::Color32 {
    match kind {
        crate::cam::toolpath::MoveKind::Cut => crate::ui::theme::CUT,
        crate::cam::toolpath::MoveKind::Rapid => crate::ui::theme::RAPID,
        crate::cam::toolpath::MoveKind::Plunge => crate::ui::theme::PLUNGE,
        crate::cam::toolpath::MoveKind::Retract => crate::ui::theme::RETRACT,
        crate::cam::toolpath::MoveKind::Join => crate::ui::theme::JOIN,
    }
}
