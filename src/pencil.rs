//! The pencil: draw a line by hand, as with a pen on paper. The line follows the pointer while the
//! button is held, shown smoothed as it will be kept, and is kept when the button is let go: smoothed
//! within the fidelity, sharp turns kept as corners. Ending near where it began (or holding Alt
//! when letting go) closes it; starting near an end of a selected open line carries that line on.
//! Its ends catch on points and lines, as the other drawing tools do.

use crate::app::*;
use crate::geom::{Path, P};
use crate::i18n::tr;
use crate::icons::Icon;
use egui::{vec2, Color32, Sense, Stroke, Ui};

impl App {
    /// The stroke being drawn, smoothed as it would be kept.
    pub(crate) fn pencil_fitted(&self) -> Option<Path> {
        if self.pencil_stroke.len() < 2 {
            return None;
        }
        let tol = (self.pencil_fidelity / self.scale as f64).max(1e-6);
        Some(crate::curvefit::fitted_with(&Path::open(self.pencil_stroke.clone()), tol, crate::curvefit::FitKind::Bezier, Some(70.0)))
    }

    /// The selected open line with an end near `at`, and whether that end is its start.
    fn pencil_continues(&self, at: P) -> Option<(u64, usize, bool)> {
        let reach = self.pencil_continue_px / self.scale as f64;
        let mut best: Option<(f64, u64, usize, bool)> = None;
        for v in self.doc.vectors.iter().filter(|v| self.selected.contains(&v.id) && self.doc.can_pick(v)) {
            for (pi, p) in v.paths.iter().enumerate().filter(|(_, p)| !p.closed && p.pts.len() >= 2) {
                for (is_start, q) in [(true, p.pts[0]), (false, *p.pts.last().unwrap())] {
                    let d = (q[0] - at[0]).hypot(q[1] - at[1]);
                    if d <= reach && best.is_none_or(|b| d < b.0) {
                        best = Some((d, v.id, pi, is_start));
                    }
                }
            }
        }
        best.map(|(_, id, pi, s)| (id, pi, s))
    }

    pub(crate) fn handle_pencil(&mut self, response: &egui::Response, pointer: Option<egui::Pos2>, alt: bool) {
        let down = response.is_pointer_button_down_on() && response.ctx.input(|i| i.pointer.primary_down());
        if down {
            let Some(p) = pointer else { return };
            let w = self.to_world(p);
            if self.pencil_stroke.is_empty() {
                // It starts on a point or line it catches, else where the pen went down.
                let start = self.smart_snap(w).map_or(w, |h| h.at);
                self.pencil_stroke.push(start);
                return;
            }
            let last = *self.pencil_stroke.last().unwrap();
            if (self.to_screen(last) - p).length() >= 1.5 {
                self.pencil_stroke.push(w);
            }
            response.ctx.request_repaint();
            return;
        }
        if !self.pencil_stroke.is_empty() {
            self.finish_pencil(alt);
        }
    }

    /// Keeps the line drawn.
    pub(crate) fn finish_pencil(&mut self, alt: bool) {
        let mut stroke = std::mem::take(&mut self.pencil_stroke);
        if stroke.len() < 2 {
            return;
        }
        // The end catches too.
        if let Some(hit) = self.smart_snap(*stroke.last().unwrap()) {
            *stroke.last_mut().unwrap() = hit.at;
        }
        let length: f64 = stroke.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum();
        if length * (self.scale as f64) < 3.0 {
            return;
        }
        let close_reach = self.pencil_close_px / self.scale as f64;
        let (start, end) = (stroke[0], *stroke.last().unwrap());
        let ends_meet = (start[0] - end[0]).hypot(start[1] - end[1]) <= close_reach && length > close_reach * 4.0;
        let tol = (self.pencil_fidelity / self.scale as f64).max(1e-6);
        let continues = self.pencil_continues(start);
        self.checkpoint();
        if let Some((id, pi, from_start)) = continues {
            // Carried on from the selected line's end: the old line as it was, then the new part.
            let fitted = crate::curvefit::fitted_with(&Path::open(stroke), tol, crate::curvefit::FitKind::Bezier, Some(70.0)).pts;
            if let Some(v) = self.doc.vectors.iter_mut().find(|v| v.id == id) {
                let old = &mut v.paths[pi];
                if from_start {
                    old.pts.reverse();
                }
                old.pts.extend(fitted.into_iter().skip(1));
                let (s, e) = (old.pts[0], *old.pts.last().unwrap());
                if alt || ((s[0] - e[0]).hypot(s[1] - e[1]) <= close_reach && old.pts.len() > 3) {
                    old.pts.pop();
                    old.closed = true;
                }
                v.prim = Prim::Free;
            }
            self.selected = vec![id];
            self.status = tr("Line carried on.").into();
            return;
        }
        let closed = alt || ends_meet;
        if closed && ends_meet {
            // Shut exactly where it began.
            *stroke.last_mut().unwrap() = start;
        }
        let mut path = crate::curvefit::fitted_with(&Path::open(stroke), tol, crate::curvefit::FitKind::Bezier, Some(70.0));
        if closed {
            if path.pts.len() > 2 && path.pts.first() == path.pts.last() {
                path.pts.pop();
            }
            path.closed = path.pts.len() >= 3;
        }
        let id = self.doc.add_vector(vec![path], Prim::Free);
        self.selected = vec![id];
        self.status = if closed { tr("Closed shape drawn.").into() } else { tr("Line drawn.").into() };
    }

    /// The line being drawn, smoothed; and where it began, ringed when letting go there would close it.
    pub(crate) fn paint_pencil(&self, painter: &egui::Painter) {
        if self.tool != Tool2::Pencil {
            return;
        }
        let accent = crate::theme::ACCENT;
        if let Some(path) = self.pencil_fitted() {
            let pts: Vec<egui::Pos2> = path.pts.iter().map(|q| self.to_screen(*q)).collect();
            painter.add(egui::Shape::line(pts, Stroke::new(2.0, accent)));
            let (start, end) = (self.pencil_stroke[0], *self.pencil_stroke.last().unwrap());
            let close_reach = self.pencil_close_px / self.scale as f64;
            if (start[0] - end[0]).hypot(start[1] - end[1]) <= close_reach && self.pencil_stroke.len() > 8 {
                painter.circle_stroke(self.to_screen(start), self.pencil_close_px as f32, Stroke::new(1.5, accent));
            }
        } else if let Some(w) = self.cursor {
            // Before drawing: a small pen point, and a ring on a selected line's end it would carry on.
            let at = self.to_screen(w);
            painter.circle_filled(at, 2.0, accent);
            if let Some((id, pi, from_start)) = self.pencil_continues(w) {
                if let Some(p) = self.doc.vectors.iter().find(|v| v.id == id).and_then(|v| v.paths.get(pi)) {
                    let end = if from_start { p.pts[0] } else { *p.pts.last().unwrap() };
                    painter.circle_stroke(self.to_screen(end), 7.0, Stroke::new(1.5, Color32::from_rgb(40, 150, 90)));
                }
            }
        }
    }

    pub(crate) fn pencil_panel(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
            crate::icons::paint(ui.painter(), r, Icon::Pencil, true);
            crate::ui::bold_sized(ui, tr("Pencil"), 15.0, crate::theme::TEXT());
        });
        ui.label(egui::RichText::new(tr("Hold the button down and draw. The line is smoothed when you let go; sharp turns stay corners.")).color(crate::theme::MUTED()));
        ui.add_space(4.0);
        ui.label(egui::RichText::new(tr("Fidelity")).strong());
        ui.horizontal(|ui| {
            ui.label(tr("Accurate"));
            ui.add(egui::Slider::new(&mut self.pencil_fidelity, 0.5..=10.0).show_value(false));
            ui.label(tr("Smoother"));
        });
        ui.add_space(4.0);
        ui.label(tr("Close when the ends are within"));
        ui.horizontal(|ui| {
            if crate::ui::number(ui, &mut self.pencil_close_px, 40.0) {
                self.pencil_close_px = self.pencil_close_px.clamp(0.0, 60.0);
            }
            ui.label(tr("pixels"));
        });
        ui.label(tr("Carry on a selected line within"));
        ui.horizontal(|ui| {
            if crate::ui::number(ui, &mut self.pencil_continue_px, 40.0) {
                self.pencil_continue_px = self.pencil_continue_px.clamp(0.0, 60.0);
            }
            ui.label(tr("pixels"));
        });
        ui.add_space(4.0);
        ui.label(egui::RichText::new(tr("Alt when letting go closes the line. Start on the end of a selected open line to carry it on. Escape leaves the pencil.")).size(12.0).color(crate::theme::MUTED()));
    }
}
