//! The pencil: draw a line by hand, as with a pen on paper. The line follows the pointer while the
//! button is held, shown smoothed as it will be kept, and is kept when the button is let go: smoothed
//! within the fidelity, sharp turns kept as corners. Ending near where it began (or holding Alt
//! when letting go) closes it; starting near an end of a selected open line carries that line on.
//! Its ends catch on points and lines, as the other drawing tools do.

use crate::geom::{Path, P};
use crate::i18n::tr;
use crate::project::Prim;
use crate::ui::app::*;
use crate::ui::icons::Icon;
use egui::{vec2, Color32, Sense, Stroke, Ui};

/// Turns sharper than this (degrees) stay corners of the drawn line.
const PENCIL_CORNER: f64 = 70.0;

/// The longest the string the pen is pulled by can be set, in pixels on screen.
const LONGEST_STRING: f64 = 80.0;

/// The pencil: the line being drawn and how it is kept.
pub(crate) struct PencilState {
    /// The pencil: the line being drawn (world points), how closely the kept line follows the hand
    /// (in pixels), and how near (pixels) ends must be to close a line or carry one on.
    pub stroke: Vec<P>,
    pub fidelity: f64,
    pub close_px: f64,
    pub continue_px: f64,
    /// How far behind the hand the pen is pulled, as by a string (in pixels): a shaky hand then
    /// draws a steady line.
    pub string_px: f64,
}

impl Default for PencilState {
    fn default() -> Self {
        PencilState { stroke: Vec::new(), fidelity: 2.5, close_px: 12.0, continue_px: 12.0, string_px: 0.0 }
    }
}

impl App {
    /// The stroke being drawn, as the curve it would be kept as: its anchors, and its line.
    fn pencil_fitted(&self) -> Option<(Vec<crate::bezier::Anchor>, Path)> {
        if self.drawing.pencil.stroke.len() < 2 {
            return None;
        }
        let tol = (self.drawing.pencil.fidelity / self.drawing.view2d.scale as f64).max(crate::geom::NEAR);
        let anchors = crate::bezier::fit(&self.drawing.pencil.stroke, false, tol, PENCIL_CORNER);
        let line = Path::open(crate::bezier::sample(&anchors, false));
        Some((anchors, line))
    }

    /// The selected open line with an end near `at`, and whether that end is its start.
    fn pencil_continues(&self, at: P) -> Option<(u64, usize, bool)> {
        let reach = self.drawing.pencil.continue_px / self.drawing.view2d.scale as f64;
        let mut best: Option<(f64, u64, usize, bool)> = None;
        for v in self.work.chosen_vectors().filter(|v| self.work.doc.sight().can_pick(v)) {
            for (pi, p) in v.paths.iter().enumerate().filter(|(_, p)| !p.closed && p.pts.len() >= 2) {
                for (is_start, q) in [(true, p.pts[0]), (false, p.pts[p.pts.len() - 1])] {
                    let d = (q[0] - at[0]).hypot(q[1] - at[1]);
                    if d <= reach && best.is_none_or(|b| d < b.0) {
                        best = Some((d, v.id, pi, is_start));
                    }
                }
            }
        }
        best.map(|(_, id, pi, s)| (id, pi, s))
    }

    pub(super) fn handle_pencil(&mut self, response: &egui::Response, pointer: Option<egui::Pos2>, alt: bool) {
        let down = response.is_pointer_button_down_on() && response.ctx.input(|i| i.pointer.primary_down());
        if down {
            let Some(p) = pointer else { return };
            let w = self.drawing.view2d.to_world(p);
            if self.drawing.pencil.stroke.is_empty() {
                // It starts on a point or line it catches, else where the pen went down.
                let start = self.smart_snap(w).map_or(w, |h| h.at);
                self.drawing.pencil.stroke.push(start);
                return;
            }
            let last = self.drawing.pencil.stroke[self.drawing.pencil.stroke.len() - 1];
            let (far, string) = ((self.drawing.view2d.to_screen(last) - p).length() as f64, self.drawing.pencil.string_px);
            if far >= string + 1.5 {
                // Pulled just near enough for the string to be straight.
                let k = 1.0 - string / far;
                self.drawing.pencil.stroke.push([last[0] + (w[0] - last[0]) * k, last[1] + (w[1] - last[1]) * k]);
            }
            response.ctx.request_repaint();
            return;
        }
        if !self.drawing.pencil.stroke.is_empty() {
            self.finish_pencil(alt);
        }
    }

    /// Keeps the line drawn.
    pub(crate) fn finish_pencil(&mut self, alt: bool) {
        let mut stroke = std::mem::take(&mut self.drawing.pencil.stroke);
        if stroke.len() < 2 {
            return;
        }
        // The end catches too.
        if let Some(end) = stroke.last_mut() {
            if let Some(hit) = self.smart_snap(*end) {
                *end = hit.at;
            }
        }
        let length: f64 = stroke.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum();
        if length * (self.drawing.view2d.scale as f64) < 3.0 {
            return;
        }
        let close_reach = self.drawing.pencil.close_px / self.drawing.view2d.scale as f64;
        let (start, end) = (stroke[0], stroke[stroke.len() - 1]);
        let ends_meet = (start[0] - end[0]).hypot(start[1] - end[1]) <= close_reach && length > close_reach * 4.0;
        let tol = (self.drawing.pencil.fidelity / self.drawing.view2d.scale as f64).max(crate::geom::NEAR);
        let continues = self.pencil_continues(start);
        self.work.checkpoint();
        if let Some(line) = continues {
            // Carried on from the selected line's end: the old line as it was, then the new part.
            let added = crate::bezier::fit(&stroke, false, tol, PENCIL_CORNER);
            self.carry_line_on(line, added, close_reach, alt);
            return;
        }
        let closed = alt || ends_meet;
        if closed && ends_meet {
            // Shut exactly where it began.
            // A stroke kept this far has two points or more.
            *stroke.last_mut().unwrap() = start;
            stroke.pop();
        }
        let anchors = crate::bezier::fit(&stroke, closed, tol, PENCIL_CORNER);
        let prim = Prim::Bezier { closed: closed && anchors.len() >= 2, anchors };
        let id = self.work.doc.add_vector(prim.paths(), prim);
        self.work.selection.shapes = vec![id];
        self.work.notices.status = if closed { tr("Closed shape drawn.").into() } else { tr("Line drawn.").into() };
    }

    /// Carries the selected line on from its end with the part just drawn, and closes it when asked
    /// or when its ends meet.
    fn carry_line_on(&mut self, (id, pi, from_start): (u64, usize, bool), added: Vec<crate::bezier::Anchor>, close_reach: f64, alt: bool) {
        if let Some(v) = self.work.doc.vectors.iter_mut().find(|v| v.id == id) {
            match &mut v.prim {
                Prim::Bezier { anchors, closed } if pi == 0 && !*closed => {
                    if from_start {
                        anchors.reverse();
                        for a in anchors.iter_mut() {
                            std::mem::swap(&mut a.back, &mut a.on);
                        }
                    }
                    // The joint is a corner: the new part may leave in any direction.
                    if let (Some(last), Some(first)) = (anchors.last_mut(), added.first()) {
                        last.on = first.on;
                        last.smooth = false;
                    }
                    anchors.extend(added.into_iter().skip(1));
                    let (s, e) = (anchors[0].at, anchors[anchors.len() - 1].at);
                    if alt || ((s[0] - e[0]).hypot(s[1] - e[1]) <= close_reach && anchors.len() > 2) {
                        // The line carried on has anchors, read just above.
                        let last = anchors.pop().unwrap();
                        anchors[0].back = last.back;
                        *closed = true;
                    }
                    v.paths = v.prim.paths();
                }
                _ => {
                    let line = crate::bezier::sample(&added, false);
                    let old = &mut v.paths[pi];
                    if from_start {
                        old.pts.reverse();
                    }
                    old.pts.extend(line.into_iter().skip(1));
                    let (s, e) = (old.pts[0], old.pts[old.pts.len() - 1]);
                    if alt || ((s[0] - e[0]).hypot(s[1] - e[1]) <= close_reach && old.pts.len() > 3) {
                        old.pts.pop();
                        old.closed = true;
                    }
                    v.prim = Prim::Free;
                }
            }
        }
        self.work.selection.shapes = vec![id];
        self.work.notices.status = tr("Line carried on.").into();
    }

    /// The line being drawn, smoothed; and where it began, ringed when letting go there would close it.
    pub(super) fn paint_pencil(&self, painter: &egui::Painter) {
        if self.drawing.tool != Tool2::Pencil {
            return;
        }
        let accent = crate::ui::theme::ACCENT;
        if let Some((anchors, path)) = self.pencil_fitted() {
            let pts: Vec<egui::Pos2> = path.pts.iter().map(|q| self.drawing.view2d.to_screen(*q)).collect();
            painter.add(egui::Shape::line(pts, Stroke::new(2.0, accent)));
            // The string, from the pen to the hand.
            if let (Some(pen), Some(hand)) =
                (self.drawing.pencil.stroke.last(), self.drawing.view2d.cursor.filter(|_| self.drawing.pencil.string_px > 0.0))
            {
                let (pen, hand) = (self.drawing.view2d.to_screen(*pen), self.drawing.view2d.to_screen(hand));
                painter.line_segment([pen, hand], Stroke::new(1.0, accent.gamma_multiply(0.5)));
                painter.circle_filled(pen, 3.0, accent);
            }
            // Its anchors as they will be.
            for a in &anchors {
                let at = self.drawing.view2d.to_screen(a.at);
                painter.rect_filled(egui::Rect::from_center_size(at, vec2(5.0, 5.0)), 0.0, Color32::WHITE);
                painter.rect_stroke(
                    egui::Rect::from_center_size(at, vec2(5.0, 5.0)),
                    0.0,
                    Stroke::new(1.0, accent),
                    egui::StrokeKind::Middle,
                );
            }
            let (start, end) = (self.drawing.pencil.stroke[0], self.drawing.pencil.stroke[self.drawing.pencil.stroke.len() - 1]);
            let close_reach = self.drawing.pencil.close_px / self.drawing.view2d.scale as f64;
            if (start[0] - end[0]).hypot(start[1] - end[1]) <= close_reach && self.drawing.pencil.stroke.len() > 8 {
                painter.circle_stroke(self.drawing.view2d.to_screen(start), self.drawing.pencil.close_px as f32, Stroke::new(1.5, accent));
            }
        } else if let Some(w) = self.drawing.view2d.cursor {
            // Before drawing: a small pen point, and a ring on a selected line's end it would carry on.
            let at = self.drawing.view2d.to_screen(w);
            painter.circle_filled(at, 2.0, accent);
            if let Some((id, pi, from_start)) = self.pencil_continues(w) {
                if let Some(p) = self.work.doc.vectors.iter().find(|v| v.id == id).and_then(|v| v.paths.get(pi)) {
                    let end = if from_start { p.pts[0] } else { p.pts[p.pts.len() - 1] };
                    painter.circle_stroke(self.drawing.view2d.to_screen(end), 7.0, Stroke::new(1.5, Color32::from_rgb(40, 150, 90)));
                }
            }
        }
    }

    /// How faded the pictures on the sheet are, to draw over them.
    fn fade_pictures(&mut self, ui: &mut Ui) {
        let Some(mut fade) = self.work.doc.bitmaps.iter().find(|b| b.visible).map(|b| b.fade) else { return };
        ui.add_space(4.0);
        ui.label(egui::RichText::new(tr("Pictures on the sheet")).strong());
        ui.horizontal(|ui| {
            ui.label(tr("Bright"));
            if ui.add(egui::Slider::new(&mut fade, 0.0..=1.0).show_value(false)).changed() {
                for b in self.work.doc.bitmaps.iter_mut().filter(|b| b.visible) {
                    b.fade = fade;
                }
                self.work.dirty = true;
            }
            ui.label(tr("Faded"));
        });
    }

    pub(crate) fn pencil_panel(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
            crate::ui::icons::paint(ui.painter(), r, Icon::Pencil, true);
            crate::ui::bold_sized(ui, tr("Pencil"), 15.0, crate::ui::theme::TEXT());
        });
        ui.label(
            egui::RichText::new(tr("Hold the button down and draw. The line is smoothed when you let go; sharp turns stay corners."))
                .color(crate::ui::theme::MUTED()),
        );
        ui.add_space(4.0);
        ui.label(egui::RichText::new(tr("Fidelity")).strong());
        ui.horizontal(|ui| {
            ui.label(tr("Accurate"));
            ui.add(egui::Slider::new(&mut self.drawing.pencil.fidelity, 0.5..=10.0).show_value(false));
            ui.label(tr("Smoother"));
        });
        ui.add_space(4.0);
        ui.label(egui::RichText::new(tr("Steady hand")).strong())
            .on_hover_text(tr("The pen follows the pointer at the end of a string: the longer it is, the steadier the line."));
        ui.horizontal(|ui| {
            ui.label(tr("Off"));
            ui.add(egui::Slider::new(&mut self.drawing.pencil.string_px, 0.0..=LONGEST_STRING).show_value(false));
            ui.label(tr("Steadier"));
        });
        self.fade_pictures(ui);
        ui.add_space(4.0);
        ui.label(tr("Close when the ends are within"));
        ui.horizontal(|ui| {
            if crate::ui::number(ui, &mut self.drawing.pencil.close_px, 40.0) {
                self.drawing.pencil.close_px = self.drawing.pencil.close_px.clamp(0.0, 60.0);
            }
            ui.label(tr("pixels"));
        });
        ui.label(tr("Carry on a selected line within"));
        ui.horizontal(|ui| {
            if crate::ui::number(ui, &mut self.drawing.pencil.continue_px, 40.0) {
                self.drawing.pencil.continue_px = self.drawing.pencil.continue_px.clamp(0.0, 60.0);
            }
            ui.label(tr("pixels"));
        });
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(tr(
                "Alt when letting go closes the line. Start on the end of a selected open line to carry it on. Escape leaves the pencil.",
            ))
            .size(12.0)
            .color(crate::ui::theme::MUTED()),
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_space((ui.available_width() - 80.0).max(0.0));
            if crate::ui::wide(ui, tr("Close"), 74.0).clicked() {
                self.drawing.pencil.stroke.clear();
                self.drawing.tool = Tool2::Select;
            }
        });
    }
}
