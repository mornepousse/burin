//! Several sheets side by side. Each sheet has its own material and origin, its own shapes and its
//! own toolpaths. The sheet being worked on is drawn as usual; the others lie beside it, in order
//! along their bottom edges, greyed with their shapes and toolpaths, and a click on one makes it the
//! sheet worked on.

use crate::app::*;
use egui::{pos2, vec2, Align2, Color32, FontId, Pos2, Rect, Shape, Stroke};

impl App {
    /// Where sheet `k` is drawn, on the screen.
    pub(crate) fn sheet_rect(&self, k: usize) -> Rect {
        let job = self.doc.sheet_job(k);
        let dx = self.doc.sheet_shift(k);
        Rect::from_two_pos(self.to_screen([dx, 0.0]), self.to_screen([dx + job.width, job.height]))
    }

    /// The greyed sheet under the pointer, if any.
    pub(crate) fn sheet_at(&self, p: Pos2) -> Option<usize> {
        if self.doc.sheet_count() < 2 || self.view3d {
            return None;
        }
        (0..self.doc.sheet_count()).filter(|k| *k != self.doc.active_sheet as usize).find(|k| self.sheet_rect(*k).contains(p))
    }

    /// A sheet's name and size, as written above it.
    fn sheet_caption(&self, k: usize) -> String {
        let job = self.doc.sheet_job(k);
        let unit = job.unit();
        let n = |v: f64| {
            let s = format!("{v:.2}");
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        };
        format!("{}   {} × {} × {} {}", tf!("Sheet {}", k + 1), n(job.width), n(job.height), n(job.thickness), unit)
    }

    /// The other sheets, greyed, with their shapes and toolpaths; and every sheet's name above it.
    pub(crate) fn paint_other_sheets(&self, painter: &egui::Painter, hovered: Option<usize>) {
        let count = self.doc.sheet_count();
        if count < 2 {
            return;
        }
        let view = painter.clip_rect();
        let active = self.doc.active_sheet as usize;
        let ground = crate::theme::SHEET;
        for k in (0..count).filter(|k| *k != active) {
            let r = self.sheet_rect(k);
            if !r.expand(30.0).intersects(view) {
                continue;
            }
            let lit = hovered == Some(k);
            let dx = self.doc.sheet_shift(k);
            let job = self.doc.sheet_job(k);
            // The sheet's colour, half faded into the bench's.
            let bench = crate::theme::WORKSPACE();
            let share = if lit { 0.62 } else { 0.5 };
            let mix = |a: u8, b: u8| (a as f32 * share + b as f32 * (1.0 - share)) as u8;
            painter.rect_filled(r, 0.0, Color32::from_rgb(mix(ground.r(), bench.r()), mix(ground.g(), bench.g()), mix(ground.b(), bench.b())));
            painter.rect_stroke(r, 0.0, Stroke::new(if lit { 1.6 } else { 1.0 }, if lit { crate::theme::ACCENT } else { Color32::from_gray(120) }), egui::StrokeKind::Middle);
            let at = |p: [f64; 2]| self.to_screen([p[0] + dx, p[1]]);
            // Its shapes, in grey.
            if self.show_vectors {
                let ink = Stroke::new(1.0, Color32::from_rgba_unmultiplied(40, 44, 52, if lit { 230 } else { 170 }));
                let shown = |v: &&Vector| v.sheet as usize == k && (!job.two_sided || v.face == 0) && self.doc.layers.get(v.layer).is_none_or(|l| l.visible);
                for v in self.doc.vectors.iter().filter(shown) {
                    for p in &v.paths {
                        let pts: Vec<Pos2> = p.pts.iter().map(|q| at(*q)).collect();
                        painter.add(if p.closed { Shape::closed_line(pts, ink) } else { Shape::line(pts, ink) });
                    }
                }
            }
            // Its toolpaths' cuts, faded in their colour.
            if self.show_toolpaths {
                for t in self.doc.toolpaths.iter().filter(|t| t.sheet as usize == k && t.visible && (!job.two_sided || t.face == 0)) {
                    let c = Color32::from_rgba_unmultiplied(t.color[0], t.color[1], t.color[2], if lit { 170 } else { 110 });
                    let mut run: Vec<Pos2> = Vec::new();
                    for m in crate::toolpath::working_moves(&t.moves) {
                        if m.rapid {
                            if run.len() >= 2 {
                                painter.add(Shape::line(std::mem::take(&mut run), Stroke::new(1.0, c)));
                            }
                            run.clear();
                            continue;
                        }
                        let q = at([m.p[0], m.p[1]]);
                        if run.last().is_none_or(|l: &Pos2| (*l - q).length() >= 1.0) {
                            run.push(q);
                        }
                    }
                    if run.len() >= 2 {
                        painter.add(Shape::line(run, Stroke::new(1.0, c)));
                    }
                }
            }
            // Its origin, faded.
            let o = at(job.origin());
            let mark = Stroke::new(1.4, Color32::from_rgba_unmultiplied(255, 138, 40, 130));
            painter.line_segment([o, o + vec2(12.0, 0.0)], mark);
            painter.line_segment([o, o - vec2(0.0, 12.0)], mark);
            painter.circle_stroke(o, 4.0, mark);
        }
        // Every sheet's name and size above it, the one worked on in the accent colour.
        for k in 0..count {
            let r = self.sheet_rect(k);
            if !r.expand(30.0).intersects(view) {
                continue;
            }
            let colour = if k == active { crate::theme::ACCENT } else { crate::theme::MUTED() };
            painter.text(pos2(r.left(), r.top() - 5.0), Align2::LEFT_BOTTOM, self.sheet_caption(k), FontId::proportional(12.0), colour);
        }
    }
}
